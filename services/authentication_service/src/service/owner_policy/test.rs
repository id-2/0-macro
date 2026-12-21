use super::*;
use chrono::Duration;
use sqlx::PgPool;

fn at(s: &str) -> Stamp {
    s.parse().unwrap()
}

fn now() -> Stamp {
    at("2026-03-01T10:17:00Z")
}

fn person() -> Identity {
    Identity {
        account_id: Uuid::from_u128(1),
        user_id: Some(Uuid::from_u128(2)),
        team_id: Some(Uuid::from_u128(3)),
        primary: true,
        agent: false,
        active: true,
        created_at: now() - Duration::days(60),
        plan: "premium".into(),
        subscribed: true,
        source: "manual".into(),
        expires_at: None,
    }
}

fn policy(rules: Value) -> Value {
    json!({"models":[{"id":"public","family":"f","routes":[
        {"channel":"internal","path":"/v1/chat/completions","provider":"p","actual_model":"m","price_micro_usd":0,"status":"available"},
        {"channel":"external","path":"/v1/chat/completions","provider":"p","actual_model":"m","price_micro_usd":0,"status":"available"}
    ]}],"rules":rules})
}

fn base() -> Value {
    json!({"id":"base","level":"base","subject":"subscribed","access":"free"})
}

fn rule(id: &str, value: Value) -> Value {
    json!({"id":id,"level":"plan","subject":"premium","limits":[
        {"period":"day","metric":"requests","value":value}
    ]})
}

fn request() -> Value {
    json!({"account_id": person().account_id, "model":"public", "channel":"internal"})
}

fn edition(policy: Value, version: i64, at: Stamp) -> Edition {
    Edition {
        version,
        at,
        policy: parse_policy(&policy).unwrap(),
    }
}

fn evaluate(doc: &Value, req: &Value) -> Value {
    simulate(
        &[edition(doc.clone(), 1, now())],
        &person(),
        &parse(req).unwrap(),
        now(),
    )
    .unwrap()
}

#[test]
fn ae7_keeps_personal_and_collaborative_allowances_separate() {
    let mut group = rule("g", json!(200));
    group["level"] = json!("group");
    group["subject"] = json!("editors");
    let mut personal = rule("personal", json!(500));
    personal["level"] = json!("user");
    personal["subject"] = json!(person().user_id);
    let mut team = rule("team", json!(100));
    team["limits"][0]["scope"] = json!("team");
    team["channel"] = json!("internal");
    team["mandatory"] = json!(true);
    let mut doc = policy(json!([
        base(),
        rule("plan", json!(100)),
        group,
        personal,
        team
    ]));
    doc["memberships"] = json!([
        {"account_id":person().account_id,"group":"editors"},
        {"account_id":person().account_id,"group":"others"}
    ]);
    let mut req = request();
    req["usage"] =
        json!([{"scope":"channel","period":"day","metric":"requests","spent":0,"held":0}]);
    let solo = evaluate(&doc, &req);
    assert_eq!(solo["remaining_requests"], 500);
    assert_eq!(solo["limits"][0]["rule_id"], "personal");
    assert_eq!(
        solo["limits"][0]["overridden_rule_ids"],
        json!(["g", "plan"])
    );
    req["team_id"] = json!(person().team_id);
    req["usage"]
        .as_array_mut()
        .unwrap()
        .push(json!({"scope":"team","period":"day","metric":"requests","spent":65,"held":5}));
    let collaborative = evaluate(&doc, &req);
    assert_eq!(collaborative["remaining_requests"], 30);
    assert_eq!(collaborative["limits"][0]["remaining"], 500);
    doc["memberships"].as_array_mut().unwrap().reverse();
    doc["rules"].as_array_mut().unwrap().reverse();
    assert_eq!(evaluate(&doc, &req), collaborative);
    doc["models"] = json!([]);
    let denied = evaluate(&doc, &req);
    assert_eq!(denied["reason"], "unknown_model");
    assert_eq!(denied["settings"]["access"], "deny");
}

#[test]
fn pareto_specificity_precedes_priority_but_not_mandatory_caps() {
    let mut model = rule("model", json!(100));
    model["model"] = json!("public");
    let mut chat = rule("chat", json!(200));
    chat["family"] = json!("f");
    chat["channel"] = json!("internal");
    chat["priority"] = json!(1);
    let mut doc = policy(json!([base(), model, chat]));
    let mut external = request();
    external["channel"] = json!("external");
    for _ in 0..2 {
        let preview = evaluate(&doc, &request());
        assert_eq!(preview["limits"][0]["value"], 200);
        assert_eq!(
            preview["settings"]["limits"][0],
            json!({"scope":"channel","id":"internal","period":"day","metric":"requests","value":200,"ruleId":"chat","overriddenRuleIds":["model"]})
        );
        assert_eq!(
            evaluate(&doc, &external)["settings"]["limits"][0]["value"],
            100
        );
        doc["rules"].as_array_mut().unwrap().reverse();
    }
    doc["rules"][2]["priority"] = json!(0);
    assert_eq!(evaluate(&doc, &request())["reason"], "conflict");
    model["channel"] = json!("internal");
    model["priority"] = json!(-100);
    model["id"] = json!("specific");
    model["limits"][0]["value"] = json!(300);
    doc["rules"].as_array_mut().unwrap().push(model);
    assert_eq!(evaluate(&doc, &request())["limits"][0]["value"], 300);
    let mut cap = rule("cap", json!(85));
    cap["mandatory"] = json!(true);
    doc["rules"].as_array_mut().unwrap().push(cap);
    assert_eq!(evaluate(&doc, &request())["limits"][0]["value"], 85);
    doc["rules"][4]["access"] = json!("deny");
    assert_eq!(evaluate(&doc, &request())["settings"]["access"], "deny");
}

#[test]
fn modes_and_distinct_channels_preserve_absent_fields() {
    let mut local = rule("local", json!("inherit"));
    local["level"] = json!("account");
    local["subject"] = json!(person().account_id);
    local["channel"] = json!("internal");
    let mut doc = policy(json!([base(), rule("generic", json!(50)), local]));
    assert_eq!(evaluate(&doc, &request())["limits"][0]["value"], 50);
    doc["rules"][2]["limits"][0]["value"] = json!("unlimited");
    let out = evaluate(&doc, &request());
    assert_eq!(out["settings"]["limits"], json!([]));
    assert_eq!(out["limits"][0]["rule_id"], "local");
    doc["rules"][2]["limits"][0]["value"] = json!("deny");
    assert_eq!(evaluate(&doc, &request())["reason"], "policy_denied");
    let mut external = request();
    external["channel"] = json!("external");
    assert_eq!(
        evaluate(&doc, &external)["settings"]["limits"][0]["value"],
        50
    );
    doc["rules"][2]["limits"][0]["value"] = json!(0);
    assert_eq!(
        evaluate(&doc, &request())["settings"]["limits"][0]["value"],
        0
    );
}

#[test]
fn ae8_opens_on_acceptance_and_uses_each_versions_calendar() {
    let mut original = rule("daily", json!(100));
    original["limits"]
        .as_array_mut()
        .unwrap()
        .push(json!({"period":"5h","metric":"requests","value":100}));
    let mut doc = policy(json!([base(), original]));
    let first = edition(doc.clone(), 1, now() - Duration::days(1));
    for item in doc["rules"][1]["limits"].as_array_mut().unwrap() {
        item["value"] = json!(50);
    }
    let history = [first, edition(doc, 2, at("2026-03-01T11:00:00Z"))];
    let mut req = request();
    req["usage"] = json!([
        {"scope":"channel","period":"5h","metric":"requests","spent":35,"held":5,
            "opened_at":now(),"policy_version":1},
        {"scope":"channel","period":"day","metric":"requests","spent":70,"held":0}
    ]);
    let run = |who: &Identity, req: &Value, t: &str| {
        simulate(&history, who, &parse(req).unwrap(), at(t)).unwrap()
    };
    let old = run(&person(), &req, "2026-03-01T15:16:59Z");
    assert_eq!(old["limits"][0]["remaining"], 60);
    assert_eq!(old["limits"][1]["remaining"], 30);
    let next = run(&person(), &req, "2026-03-01T15:17:00Z");
    assert_eq!(next["limits"][0]["value"], 50);
    assert_eq!(next["limits"][0]["version"], 2);
    assert_eq!(next["limits"][1]["version"], 1);
    let new = Identity {
        created_at: at("2026-03-01T11:01:00Z"),
        ..person()
    };
    let mut unopened = request();
    unopened["usage"] =
        json!([{"scope":"channel","period":"5h","metric":"requests","spent":0,"held":0}]);
    for who in [&new, &person()] {
        let fresh = run(who, &unopened, "2026-03-01T11:02:00Z");
        assert_eq!(fresh["limits"][0]["value"], 50);
        assert_eq!(fresh["limits"][0]["remaining"], 50);
    }
    assert_eq!(
        run(&new, &unopened, "2026-03-01T11:02:00Z")["limits"][1]["value"],
        50
    );
    assert_eq!(
        run(&person(), &request(), "2026-03-02T00:00:00Z")["limits"][1]["value"],
        50
    );
}

#[test]
fn calendar_resets_at_local_midnight_across_dst_and_zone_change() {
    let zone = chrono_tz::America::New_York;
    for (period, before, reset) in [
        (Period::Day, "2026-03-08T05:00:00Z", "2026-03-09T04:00:00Z"),
        (Period::Day, "2026-11-01T04:00:00Z", "2026-11-02T05:00:00Z"),
        (Period::Week, "2026-03-08T23:00:00Z", "2026-03-09T04:00:00Z"),
        (
            Period::Month,
            "2026-04-01T03:59:59Z",
            "2026-04-01T04:00:00Z",
        ),
        (
            Period::Minute,
            "2026-04-01T03:59:59Z",
            "2026-04-01T04:00:00Z",
        ),
    ] {
        assert_eq!(windows::next_boundary(period, at(before), zone), at(reset));
        assert!(windows::next_boundary(period, at(reset), zone) > at(reset));
    }
    let mut old = policy(json!([base(), rule("day", json!(100))]));
    old["time_zone"] = json!("America/New_York");
    let new = policy(json!([base(), rule("day", json!(40))]));
    let history = [
        edition(old, 1, now()),
        edition(new, 2, at("2026-03-08T18:00:00Z")),
    ];
    for (t, expected) in [("2026-03-09T03:59:59Z", 100), ("2026-03-09T04:00:00Z", 40)] {
        let result = simulate(&history, &person(), &parse(&request()).unwrap(), at(t)).unwrap();
        assert_eq!(result["limits"][0]["value"], expected);
    }
}

#[test]
fn unknown_package_does_not_remove_an_open_paid_cap() {
    let mut paid = base();
    paid["access"] = json!("paid");
    let mut original = policy(json!([
        paid,
        {"id":"package","level":"base","subject":"subscribed","limits":[
            {"period":"5h","metric":"requests","value":10}
        ]}
    ]));
    original["models"][0]["routes"][0]["price_micro_usd"] = json!(1);
    let first = edition(original.clone(), 1, now() - Duration::days(1));
    original["rules"].as_array_mut().unwrap().pop();
    let published = now() + Duration::minutes(43);
    let history = [first, edition(original, 2, published)];
    let mut req = request();
    req["consent_until"] = json!(published + Duration::days(1));
    req["funding_micro_usd"] = json!(1);
    let run = |req: &Value, at| simulate(&history, &person(), &parse(req).unwrap(), at).unwrap();
    let during = published + Duration::minutes(2);
    let unknown = run(&req, during);
    assert_eq!(unknown["allowed"], false);
    assert_eq!(unknown["reason"], "usage_unknown");
    assert_eq!(unknown["settings"], Value::Null);

    req["usage"] =
        json!([{"scope":"channel","period":"5h","metric":"requests","spent":0,"held":0}]);
    assert_eq!(run(&req, during)["allowed"], true);
    req["usage"][0]["opened_at"] = json!(now());
    req["usage"][0]["policy_version"] = json!(1);
    req["usage"][0]["spent"] = json!(10);
    assert_eq!(run(&req, during)["reason"], "quota_exceeded");
    assert_eq!(run(&req, now() + Duration::hours(5))["allowed"], true);
    req.as_object_mut().unwrap().remove("usage");
    assert_eq!(run(&req, published + Duration::hours(5))["allowed"], true);
}

#[test]
fn open_package_uses_its_captured_version_during_overlap_and_after_rollback() {
    let doc = |value| {
        let mut quota = rule("quota", json!(value));
        quota["limits"][0]["period"] = json!("5h");
        policy(json!([base(), quota]))
    };
    let published = now();
    let opened = published + Duration::seconds(1);
    let rolled_back = opened + Duration::seconds(1);
    let history = [
        edition(doc(100), 1, published - Duration::days(1)),
        edition(doc(50), 2, published),
        edition(doc(100), 3, rolled_back),
    ];
    let mut req = request();
    req["usage"] = json!([{
        "scope":"channel","period":"5h","metric":"requests","spent":35,"held":5,
        "opened_at":opened,"policy_version":1
    }]);
    let run = |req: &Value, at| simulate(&history, &person(), &parse(req).unwrap(), at);

    // The opening reader still observed v1 after v2 acquired its timestamp.
    let overlap = run(&req, opened).unwrap();
    assert_eq!(overlap["limits"][0]["version"], 1);
    assert_eq!(overlap["limits"][0]["remaining"], 60);
    assert_eq!(
        overlap["limits"][0]["reset"],
        json!(opened + Duration::hours(5))
    );
    let before_commit = simulate(&history[..1], &person(), &parse(&req).unwrap(), opened).unwrap();
    assert_eq!(before_commit, overlap);

    req["usage"][0]["policy_version"] = json!(2);
    let pinned = run(&req, rolled_back).unwrap();
    assert_eq!(pinned["limits"][0]["version"], 2);
    assert_eq!(pinned["limits"][0]["remaining"], 10);
    let reopened = run(&req, opened + Duration::hours(5)).unwrap();
    assert_eq!(reopened["limits"][0]["version"], 3);
    assert_eq!(reopened["limits"][0]["remaining"], 100);

    let mut invalid = req.clone();
    invalid["usage"][0]["policy_version"] = Value::Null;
    assert!(matches!(
        run(&invalid, rolled_back),
        Err(ChangeError::Invalid)
    ));
    invalid["usage"][0]["policy_version"] = json!(2);
    invalid["usage"][0]["opened_at"] = Value::Null;
    invalid["usage"][0]["spent"] = json!(0);
    invalid["usage"][0]["held"] = json!(0);
    assert!(matches!(
        run(&invalid, rolled_back),
        Err(ChangeError::Invalid)
    ));
    invalid["usage"][0]["period"] = json!("day");
    assert!(matches!(
        run(&invalid, rolled_back),
        Err(ChangeError::Invalid)
    ));

    let mut mixed = req.clone();
    mixed["usage"].as_array_mut().unwrap().push(json!({
        "scope":"channel","period":"5h","metric":"tokens","spent":1,"held":0,
        "opened_at":opened,"policy_version":1
    }));
    assert!(matches!(
        run(&mixed, rolled_back),
        Err(ChangeError::Invalid)
    ));
    mixed["usage"][1]["policy_version"] = json!(2);
    mixed["usage"][1]["opened_at"] = json!(published);
    assert!(matches!(
        run(&mixed, rolled_back),
        Err(ChangeError::Invalid)
    ));

    for version in [0, 3, 99] {
        let mut invalid = req.clone();
        invalid["usage"][0]["policy_version"] = json!(version);
        assert!(matches!(
            run(&invalid, rolled_back),
            Err(ChangeError::Invalid)
        ));
    }
    assert!(matches!(run(&req, published), Err(ChangeError::Invalid)));
}

#[test]
fn newly_allowed_model_still_uses_the_previous_account_month() {
    let old = policy(json!([
        base(),
        {"id":"account-cap","level":"base","subject":"subscribed","mandatory":true,"limits":[
            {"scope":"account","period":"month","metric":"requests","value":100}
        ]}
    ]));
    let mut new = old.clone();
    let mut model = old["models"][0].clone();
    model["id"] = json!("new");
    new["models"].as_array_mut().unwrap().push(model);
    let history = [
        edition(old, 1, now()),
        edition(new, 2, at("2026-03-03T11:00:00Z")),
    ];
    let mut req = request();
    req["model"] = json!("new");
    req["usage"] =
        json!([{"scope":"account","period":"month","metric":"requests","spent":100,"held":0}]);
    let req = parse(&req).unwrap();
    let evaluate_at = |instant| simulate(&history, &person(), &req, at(instant)).unwrap();
    assert_eq!(
        evaluate_at("2026-03-03T23:59:59Z")["reason"],
        "unknown_model"
    );
    let denied = evaluate_at("2026-03-04T00:00:00Z");
    assert_eq!(denied["reason"], "quota_exceeded");
    assert_eq!(denied["access_version"], 2);
    assert_eq!(denied["limits"][0]["version"], 1);
    assert_eq!(denied["remaining_requests"], 0);
}

#[test]
fn calendar_details_remain_exact_when_one_core_timezone_cannot_represent_them() {
    let mut old = policy(json!([
        base(), rule("daily", json!(100)),
        {"id":"weekly","level":"plan","subject":"premium","limits":[
            {"period":"week","metric":"requests","value":500}
        ]}
    ]));
    old["time_zone"] = json!("America/New_York");
    let mut new = old.clone();
    new["time_zone"] = json!("UTC");
    new["rules"][1]["limits"][0]["value"] = json!(50);
    let history = [
        edition(old, 1, now()),
        edition(new, 2, at("2026-03-04T18:00:00Z")),
    ];
    let mut req = request();
    req["usage"] = json!([
        {"scope":"channel","period":"day","metric":"requests","spent":10,"held":0},
        {"scope":"channel","period":"week","metric":"requests","spent":40,"held":0}
    ]);
    let req = parse(&req).unwrap();
    let evaluate_at = |instant| simulate(&history, &person(), &req, at(instant)).unwrap();
    let old = evaluate_at("2026-03-05T04:59:59Z");
    assert_eq!(old["settings"]["timeZone"], "America/New_York");
    let mixed = evaluate_at("2026-03-06T00:00:00Z");
    assert_eq!(mixed["allowed"], false);
    assert_eq!(mixed["settings"], Value::Null);
    assert_eq!(mixed["projection_error"], "mixed_time_zones");
    assert_eq!(mixed["limits"][0]["version"], 2);
    assert_eq!(
        mixed["limits"][0]["reset"],
        json!(at("2026-03-07T00:00:00Z"))
    );
    assert_eq!(mixed["limits"][1]["version"], 1);
    assert_eq!(mixed["limits"][1]["time_zone"], "America/New_York");
    assert_eq!(
        mixed["limits"][1]["reset"],
        json!(at("2026-03-09T04:00:00Z"))
    );
    let rollover = evaluate_at("2026-03-09T04:00:00Z");
    assert_eq!(rollover["settings"], Value::Null);
    assert_eq!(rollover["projection_error"], "calendar_rollover");
    assert_eq!(rollover["limits"][1]["remaining"], Value::Null);
    assert_eq!(
        evaluate_at("2026-03-16T00:00:00Z")["settings"]["timeZone"],
        "UTC"
    );
}

#[test]
fn entitlement_comparison_changes_published_rights_without_erasing_personal_denials() {
    let who = person();
    let mut free = base();
    free["level"] = json!("plan");
    free["subject"] = json!("rox_pilot");
    let mut original = policy(json!([
        free,
        {"id":"premium","level":"plan","subject":"premium","access":"paid","limits":[
            {"scope":"account","period":"month","metric":"requests","value":100}
        ]},
        {"id":"exception","level":"user","subject":who.user_id,"channel":"internal","access":"deny","mandatory":true}
    ]));
    let mut priced = original["models"][0].clone();
    priced["id"] = json!("priced");
    priced["routes"][1]["price_micro_usd"] = json!(100);
    original["models"].as_array_mut().unwrap().push(priced);
    let live = edition(original.clone(), 1, now() - Duration::days(3));
    original["rules"][1]["access"] = json!("included");
    let future = edition(original, 2, now());
    let history = [live, future];
    let people = [&who];
    let before = projection::rights(&history, &people, now(), Some("rox_pilot"));
    let after = projection::rights(&history, &people, now(), Some("premium"));
    let api = projection::rights_for_channel(
        &history,
        &people,
        now(),
        Some("premium"),
        Some(Channel::External),
    );
    assert_eq!(api["access_version"], after["access_version"]);
    assert_eq!(
        api["rights"].as_array().unwrap(),
        &after["rights"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|right| right["channel"] == "external")
            .cloned()
            .collect::<Vec<_>>(),
    );
    let external = |value: &Value, model: &str| {
        value["rights"]
            .as_array()
            .unwrap()
            .iter()
            .position(|right| right["channel"] == "external" && right["model"] == model)
            .unwrap()
    };
    assert_eq!(before["scope"], "account_plan");
    assert_eq!(before["key_specific_rights_evaluated"], false);
    assert_eq!(before["access_version"], 1);
    assert_eq!(
        before["rights"][external(&before, "public")]["access"],
        "free"
    );
    assert_eq!(
        before["rights"][external(&before, "priced")]["reason"],
        "route_forbidden"
    );
    assert_eq!(
        after["rights"][external(&after, "priced")]["access"],
        "paid"
    );
    assert_eq!(
        after["rights"][external(&after, "public")]["limits"][0]["value"],
        100
    );
    assert!(
        after["rights"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|right| right["channel"] == "internal")
            .all(|right| right["access"] == "deny")
    );
    let later = projection::rights(
        &history,
        &people,
        at("2026-03-02T00:00:00Z"),
        Some("premium"),
    );
    assert_eq!(later["access_version"], 2);
    assert_eq!(
        later["rights"][external(&later, "public")]["access"],
        "included"
    );
    assert_eq!(
        later["rights"][external(&later, "public")]["limits"][0]["version"],
        1
    );
}

#[test]
fn paid_requires_current_right_consent_and_price_even_after_key_change() {
    let mut doc = policy(json!([base(), rule("max", json!(100))]));
    doc["rules"][0]["access"] = json!("paid");
    doc["models"][0]["routes"][0]["price_micro_usd"] = json!(10);
    let mut req = request();
    assert_eq!(evaluate(&doc, &req)["reason"], "consent_required");
    req["consent_until"] = json!(now() + Duration::minutes(1));
    req["funding_micro_usd"] = json!(10);
    assert_eq!(evaluate(&doc, &req)["reason"], "usage_unknown");
    req["usage"] =
        json!([{"scope":"channel","period":"day","metric":"requests","spent":70,"held":0}]);
    assert_eq!(evaluate(&doc, &req)["remaining_requests"], 30);
    req["key_id"] = json!(Uuid::from_u128(500));
    let expired = Identity {
        expires_at: Some(now()),
        ..person()
    };
    let denied = simulate(
        &[edition(doc.clone(), 1, now())],
        &expired,
        &parse(&req).unwrap(),
        now(),
    )
    .unwrap();
    assert_eq!(denied["settings"]["access"], "deny");
    doc["models"][0]["routes"][0]["price_micro_usd"] = Value::Null;
    assert_eq!(evaluate(&doc, &req)["reason"], "price_unknown");
    doc["models"][0]["routes"][0]["price_micro_usd"] = json!(10);
    doc["rules"][0]["access"] = json!("free");
    assert_eq!(evaluate(&doc, &req)["reason"], "route_forbidden");
    for (state, reason) in [
        ("unavailable", "provider_unavailable"),
        ("error", "technical_error"),
    ] {
        doc["models"][0]["routes"][0]["status"] = json!(state);
        assert_eq!(evaluate(&doc, &req)["reason"], reason);
    }
}

#[test]
fn unsupported_core_fields_limits_and_injected_identity_are_rejected() {
    let doc = policy(json!([base(), rule("quota", json!(1))]));
    for (key, value) in [
        ("metric", json!("cost")),
        ("period", json!("hour")),
        ("scope", json!("team")),
        ("value", json!(9007199254740992u64)),
        ("anything", json!(true)),
    ] {
        let mut broken = doc.clone();
        broken["rules"][1]["limits"][0][key] = value;
        assert!(parse_policy(&broken).is_err());
    }
    let mut broken = doc;
    broken["rules"][1]["limits"][0]["period"] = json!("minute");
    broken["rules"][1]["limits"][0]["metric"] = json!("budgetMicroUsd");
    assert!(parse_policy(&broken).is_err());
    let mut req = request();
    req["plan"] = json!("max");
    assert!(parse::<Simulation>(&req).is_err());
    assert!(
        parse::<Command>(
            &json!({"action":"publish","expected_version":1,"expected_revision":2,"policy":{}})
        )
        .is_err()
    );
}

#[test]
fn hierarchy_is_per_field_and_explicit_account_caps_are_shared() {
    let mut rules = vec![base()];
    let key = Uuid::from_u128(200);
    for (i, (level, subject)) in [
        ("plan", "premium".to_owned()),
        ("type", "person".to_owned()),
        ("category", "trial".to_owned()),
        ("group", "editors".to_owned()),
        ("account", person().account_id.to_string()),
        ("user", person().user_id.unwrap().to_string()),
        ("key", key.to_string()),
    ]
    .into_iter()
    .enumerate()
    {
        let mut item = rule(level, json!(i + 1));
        item["level"] = json!(level);
        item["subject"] = json!(subject);
        if level == "key" {
            item["account_id"] = json!(person().account_id);
        }
        if level == "category" {
            item["limits"]
                .as_array_mut()
                .unwrap()
                .push(json!({"period":"minute","metric":"tokens","value":600}));
        }
        rules.push(item);
    }
    let mut cap = rule("bound", json!(15));
    cap["limits"][0]["scope"] = json!("account");
    cap["mandatory"] = json!(true);
    rules.push(cap);
    let mut doc = policy(json!(rules));
    doc["memberships"] = json!([
        {"account_id":person().account_id,"group":"editors"},
        {"account_id":person().account_id,"category":"trial"}
    ]);
    let mut req = request();
    req["key_id"] = json!(key);
    let result = evaluate(&doc, &req);
    assert_eq!(result["settings"]["limits"][0]["scope"], "account");
    assert_eq!(result["settings"]["limits"][0]["id"], "*");
    assert_eq!(result["limits"][1]["rule_id"], "category");
    assert_eq!(result["limits"][2]["rule_id"], "key");
    assert_eq!(result["limits"][2]["value"], 7);
    req["key_id"] = json!(Uuid::from_u128(201));
    assert_eq!(evaluate(&doc, &req)["limits"][2]["rule_id"], "user");
    req["channel"] = json!("external");
    assert_eq!(evaluate(&doc, &req)["settings"]["limits"][0]["value"], 15);
    req["team_id"] = json!(person().team_id);
    assert!(matches!(
        simulate(
            &[edition(doc, 1, now())],
            &person(),
            &parse(&req).unwrap(),
            now()
        ),
        Err(ChangeError::Invalid)
    ));
}

#[test]
fn supported_dimensions_survive_projection_and_deficits_distinguish_usage_from_denials() {
    let mut dimensions = Vec::new();
    for (period, metrics) in [
        ("concurrent", 1),
        ("minute", 2),
        ("5h", 3),
        ("day", 3),
        ("week", 3),
        ("month", 3),
    ] {
        for metric in ["requests", "tokens", "budgetMicroUsd"]
            .into_iter()
            .take(metrics)
        {
            dimensions.push(json!({"period":period,"metric":metric,"value":10}));
        }
    }
    let mut all = base();
    all["limits"] = json!(dimensions);
    let doc = policy(json!([all]));
    let mut req = request();
    req["tokens"] = json!(5);
    req["usage"] = json!([{"scope":"channel","period":"minute","metric":"tokens","spent":6,"held":2,"forecast_demand":200}]);
    let result = evaluate(&doc, &req);
    assert_eq!(result["reason"], "quota_exceeded");
    assert_eq!(result["limits"][2]["deficit"], 3);
    assert_eq!(result["limits"][2]["remaining"], 2);
    assert_eq!(result["limits"][2]["forecast_deficit"], 198);
    assert_eq!(result["limits"][0]["forecast_deficit"], Value::Null);
    for (limit, dimension) in dimensions.iter().enumerate() {
        assert_eq!(
            result["settings"]["limits"][limit]["period"],
            dimension["period"]
        );
        assert_eq!(
            result["settings"]["limits"][limit]["metric"],
            dimension["metric"]
        );
    }
    let mut context: Simulation = parse(&request()).unwrap();
    context.team_id = Some(Uuid::from_u128(4));
    assert!(matches!(
        simulate(&[edition(doc, 1, now())], &person(), &context, now()),
        Err(ChangeError::Forbidden)
    ));
}

#[test]
fn routing_never_widens_free_access_and_a_quota_rejection_is_not_a_provider_error() {
    let mut doc = policy(json!([base(), rule("day", json!(100))]));
    let mut free = doc["models"][0]["routes"][0].clone();
    free["provider"] = json!("fallback");
    doc["models"][0]["routes"][0]["price_micro_usd"] = json!(40);
    doc["models"][0]["routes"]
        .as_array_mut()
        .unwrap()
        .push(free);
    let mut req = request();
    req["usage"] =
        json!([{"scope":"channel","period":"day","metric":"requests","spent":95,"held":5}]);
    let exhausted = evaluate(&doc, &req);
    assert_eq!(
        exhausted["settings"]["allowedProviders"],
        json!(["fallback"])
    );
    assert_eq!(exhausted["reason"], "quota_exceeded");
    req["provider"] = json!("p");
    assert_eq!(evaluate(&doc, &req)["reason"], "route_forbidden");
    req["provider"] = json!("fallback");
    req["actual_model"] = json!("different");
    assert_eq!(evaluate(&doc, &req)["settings"]["access"], "deny");
}

#[test]
fn deleted_limits_last_their_window_and_draft_edits_retain_exceptions() {
    let mut exception = rule("personal", json!(500));
    exception["level"] = json!("account");
    exception["subject"] = json!(person().account_id);
    let mut new = parse_policy(&policy(json!([base()]))).unwrap();
    let prior = policy(json!([base(), exception]));
    retain_exceptions(&parse_policy(&prior).unwrap(), &mut new, BTreeSet::new()).unwrap();
    assert_eq!(evaluate(&json!(new), &request())["limits"][0]["value"], 500);
    let history = [
        edition(prior, 1, now() - Duration::days(3)),
        edition(policy(json!([base()])), 2, now()),
    ];
    let req = parse(&request()).unwrap();
    let before = simulate(&history, &person(), &req, now()).unwrap();
    let after = simulate(&history, &person(), &req, at("2026-03-02T00:00:00Z")).unwrap();
    assert_eq!(before["limits"][0]["value"], 500);
    assert_eq!(after["limits"], json!([]));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn scheduled_manual_right_and_conflict_boundaries_use_the_real_directory(db: PgPool) {
    let who = person();
    let owner = Uuid::now_v7();
    let mut tx = db.begin().await.unwrap();
    sqlx::query!(
        "INSERT INTO accounts (id,status) VALUES ($1,'active')",
        who.account_id
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let t = sqlx::query_scalar!(r#"SELECT transaction_timestamp() AS "now!""#)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let starts = t + Duration::hours(1);
    let ends = t + Duration::hours(2);
    sqlx::query!(
        "INSERT INTO owner_plan_assignments (assignment_id,account_id,plan_tier,starts_at,ends_at,created_by)
         VALUES ($1,$2,'premium',$3,$4,$5)",Uuid::now_v7(),who.account_id,starts,ends,owner
    ).execute(&mut *tx).await.unwrap();
    let mut model = rule("specific", json!(100));
    model["model"] = json!("public");
    let mut chat = rule("family", json!(200));
    chat["family"] = json!("f");
    chat["channel"] = json!("internal");
    chat["starts_at"] = json!(starts);
    let mut input = json!({"action":"draft","expected_version":0,"expected_revision":0,
        "policy":policy(json!([base(),model,chat]))});
    let previewed = preview(&mut tx, &input).await.unwrap();
    assert_eq!(previewed.after["publishable"], false);
    assert_eq!(
        previewed.after["conflicts"][0]["account_id"],
        json!(who.account_id)
    );
    input["policy"]["rules"][2]["priority"] = json!(1);
    execute(&mut tx, owner, Uuid::now_v7(), &input)
        .await
        .unwrap();
    let publish = json!({"action":"publish","expected_version":0,"expected_revision":1});
    execute(&mut tx, owner, Uuid::now_v7(), &publish)
        .await
        .unwrap();
    for (date, expected) in [
        (starts - Duration::microseconds(1), "deny"),
        (starts, "free"),
        (ends, "deny"),
    ] {
        let mut req = request();
        req["at"] = json!(date);
        req["usage"] =
            json!([{"scope":"channel","period":"day","metric":"requests","spent":70,"held":5}]);
        let view = read(&mut tx, json!({"request":req})).await.unwrap();
        let decision = &view["request"]["published"];
        assert_eq!(decision["settings"]["access"], expected);
        if date == starts {
            assert_eq!(view["request"]["entitlement"]["source"], "manual");
            assert_eq!(decision["remaining_requests"], 125);
            assert_eq!(decision["settings"]["limits"][0]["value"], 200);
        }
    }
    assert_eq!(
        sqlx::query_scalar!("SELECT plan_tier FROM accounts WHERE id=$1", who.account_id)
            .fetch_one(&mut *tx)
            .await
            .unwrap(),
        "rox_pilot"
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn second_publication_matches_rollout_and_rollback_keeps_the_open_package(db: PgPool) {
    let who = person();
    let owner = Uuid::now_v7();
    let mut tx = db.begin().await.unwrap();
    let published = head(&mut tx, false).await.unwrap().now;
    let created = published - Duration::days(4);
    let first = published - Duration::days(2);
    let opened = published - Duration::minutes(43);
    sqlx::query!(
        "INSERT INTO accounts (id,status,created_at) VALUES ($1,'active',$2)",
        who.account_id,
        created,
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let zone = if windows::next_boundary(Period::Day, published, chrono_tz::UTC)
        < published + Duration::hours(1)
    {
        chrono_tz::Pacific::Auckland
    } else {
        chrono_tz::UTC
    };
    let doc = |value: u64| {
        let mut free = base();
        free["subject"] = json!("unsubscribed");
        let mut quota = rule("quota", json!(value));
        quota["level"] = json!("base");
        quota["subject"] = json!("unsubscribed");
        quota["limits"]
            .as_array_mut()
            .unwrap()
            .push(json!({"period":"5h","metric":"requests","value":value}));
        let mut doc = policy(json!([free, quota]));
        doc["time_zone"] = json!(zone);
        doc
    };
    let original = doc(100);
    sqlx::query!(
        "INSERT INTO owner_policy_versions
         (version,revision,published_at,policy,command_id,actor_account_id)
         VALUES (1,1,$1,$2,$3,$4)",
        first,
        &original,
        Uuid::now_v7(),
        owner,
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query!("UPDATE owner_policy_head SET version=1,revision=1 WHERE singleton")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut reader = db.begin().await.unwrap();
    let mut tx = db.begin().await.unwrap();
    let started: Stamp = sqlx::query_scalar("SELECT transaction_timestamp()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let mut lowered = doc(50);
    lowered["rules"].as_array_mut().unwrap().reverse();
    let draft =
        json!({"action":"draft","expected_version":1,"expected_revision":1,"policy":lowered});
    execute(&mut tx, owner, Uuid::now_v7(), &draft)
        .await
        .unwrap();
    let mut req = request();
    req["usage"] = json!([
        {"scope":"channel","period":"day","metric":"requests","spent":70,"held":0},
        {"scope":"channel","period":"5h","metric":"requests","spent":70,"held":0,
            "opened_at":opened,"policy_version":1}
    ]);
    let query = json!({"request":req});
    let view = read(&mut tx, query.clone()).await.unwrap();
    assert_eq!(view["request"]["draft"]["remaining_requests"], 0);
    assert_eq!(view["request"]["draft"]["limits"][0]["version"], 2);
    assert_eq!(view["request"]["draft"]["limits"][0]["spent"], 70);
    assert_eq!(view["request"]["rollout"]["remaining_requests"], 30);
    assert_eq!(view["request"]["rollout"]["limits"][0]["version"], 1);
    assert_eq!(view["request"]["rollout"]["limits"][0]["period"], "5h");
    assert_eq!(view["request"]["rollout"]["limits"][1]["period"], "day");

    let publish = json!({"action":"publish","expected_version":1,"expected_revision":2});
    execute(&mut tx, owner, Uuid::now_v7(), &publish)
        .await
        .unwrap();
    // The writer assigned its publication time, but the opening transaction
    // still sees only v1 until the writer commits.
    let observed = head(&mut reader, false).await.unwrap();
    assert_eq!(observed.version, 1);
    tx.commit().await.unwrap();
    let mut tx = reader;
    let live = read(&mut tx, query.clone()).await.unwrap();
    assert_eq!(live["request"]["published"], view["request"]["rollout"]);
    assert_eq!(live["history"][0]["version"], 2);
    let published_at: Stamp = parse(&live["history"][0]["published_at"]).unwrap();
    assert!(published_at > started);
    assert!(observed.now > published_at);

    let mut overlap_query = query.clone();
    overlap_query["request"]["usage"][1]["opened_at"] = json!(observed.now);
    let overlap = read(&mut tx, overlap_query).await.unwrap();
    assert_eq!(overlap["request"]["published"]["limits"][0]["version"], 1);
    assert_eq!(
        overlap["request"]["published"]["limits"][0]["remaining"],
        30
    );

    let reset = opened + Duration::hours(5);
    let at_reset = |instant| {
        let mut q = query.clone();
        q["request"]["at"] = json!(instant);
        q
    };
    let just_before = read(&mut tx, at_reset(reset - Duration::microseconds(1)))
        .await
        .unwrap();
    assert_eq!(
        just_before["request"]["published"]["limits"][0]["remaining"],
        30
    );
    let after = read(&mut tx, at_reset(reset)).await.unwrap();
    assert_eq!(after["request"]["published"]["limits"][0]["remaining"], 50);
    assert_eq!(after["request"]["published"]["limits"][0]["version"], 2);

    let rollback =
        json!({"action":"rollback","version":1,"expected_version":2,"expected_revision":3});
    execute(&mut tx, owner, Uuid::now_v7(), &rollback)
        .await
        .unwrap();
    let restored = read(&mut tx, query.clone()).await.unwrap();
    assert_eq!(
        restored["history"]
            .as_array()
            .unwrap()
            .iter()
            .map(|release| release["version"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [3, 2, 1]
    );
    assert_eq!(
        restored["request"]["published"]["limits"][0]["remaining"],
        30
    );
    let restored_reset = read(&mut tx, at_reset(reset)).await.unwrap();
    assert_eq!(
        restored_reset["request"]["published"]["limits"][0]["version"],
        3
    );
    assert_eq!(
        restored_reset["request"]["published"]["limits"][0]["remaining"],
        100
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn versioned_draft_preview_publish_conflict_and_rollback(db: PgPool) {
    let who = person();
    let owner = Uuid::now_v7();
    let mut tx = db.begin().await.unwrap();
    sqlx::query!(
        "INSERT INTO accounts (id,status) VALUES ($1,'active')",
        who.account_id
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let mut generic = base();
    generic["subject"] = json!("unsubscribed");
    let mut group = rule("g1", json!(10));
    group["level"] = json!("group");
    group["subject"] = json!("one");
    let mut doc = policy(json!([generic, group]));
    doc["memberships"] = json!([{"account_id":who.account_id,"group":"one"},{"account_id":who.account_id,"group":"two"}]);
    let draft = |v, r, d: &Value| json!({"action":"draft","expected_version":v,"expected_revision":r,"policy":d});
    let publish = |v, r| json!({"action":"publish","expected_version":v,"expected_revision":r});
    let initial = draft(0, 0, &doc);
    let before = preview(&mut tx, &initial).await.unwrap();
    assert_eq!(
        before.after,
        preview(&mut tx, &initial).await.unwrap().after
    );
    assert_eq!(read(&mut tx, json!({})).await.unwrap()["revision"], 0);
    execute(&mut tx, owner, Uuid::now_v7(), &initial)
        .await
        .unwrap();
    let query = json!({"request":request()});
    let simulation = read(&mut tx, query.clone()).await.unwrap();
    let publish_one = publish(0, 1);
    execute(&mut tx, owner, Uuid::now_v7(), &publish_one)
        .await
        .unwrap();
    assert_eq!(
        simulation["request"]["draft"]["settings"],
        read(&mut tx, query).await.unwrap()["request"]["published"]["settings"]
    );
    assert!(matches!(
        execute(&mut tx, owner, Uuid::now_v7(), &publish_one).await,
        Err(ChangeError::Conflict)
    ));
    group["subject"] = json!("two");
    group["id"] = json!("g2");
    group["limits"][0]["value"] = json!(20);
    doc["rules"].as_array_mut().unwrap().push(group);
    let conflict = draft(1, 2, &doc);
    let info = preview(&mut tx, &conflict).await.unwrap();
    assert_eq!(
        info.after["conflicts"][0]["account_id"],
        json!(who.account_id)
    );
    execute(&mut tx, owner, Uuid::now_v7(), &conflict)
        .await
        .unwrap();
    assert!(matches!(
        execute(&mut tx, owner, Uuid::now_v7(), &publish(1, 3)).await,
        Err(ChangeError::Conflict)
    ));
    assert_eq!(read(&mut tx, json!({})).await.unwrap()["version"], 1);
    doc["rules"][2]["priority"] = json!(5);
    execute(&mut tx, owner, Uuid::now_v7(), &draft(1, 3, &doc))
        .await
        .unwrap();
    assert!(matches!(
        preview(&mut tx, &publish(1, 3)).await,
        Err(ChangeError::Conflict)
    ));
    execute(&mut tx, owner, Uuid::now_v7(), &publish(1, 4))
        .await
        .unwrap();
    let rollback =
        json!({"action":"rollback","version":1,"expected_version":2,"expected_revision":5});
    let receipt = execute(&mut tx, owner, Uuid::now_v7(), &rollback)
        .await
        .unwrap();
    assert_eq!(receipt["version"], 3);
    let restored = read(&mut tx, json!({"limit":1})).await.unwrap();
    assert_eq!(restored["history"][0]["rollback_of"], 1);
    assert_eq!(restored["live"]["rules"][1]["limits"][0]["value"], 10);
    let previous = read(&mut tx, json!({"version":2,"offset":1,"limit":1}))
        .await
        .unwrap();
    assert_eq!(previous["history"][0]["version"], 2);
    assert_eq!(previous["live"]["rules"][2]["priority"], 5);
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT count(*) FROM owner_policy_targets WHERE version=1 AND account_id=$1",
            who.account_id
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap(),
        Some(2)
    );
}
