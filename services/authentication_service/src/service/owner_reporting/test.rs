//! Runtime tests for owner reporting (no compile-time query macros).
//!
//! Each test returns early when `DATABASE_URL` is unset, mirroring the
//! account-lifecycle suite. Tests assume migrations through
//! `20261215070000_owner_reporting.sql` are applied.

use std::collections::BTreeMap;

use chrono::{TimeZone, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use super::*;

async fn test_pool() -> Option<PgPool> {
    let database_url = std::env::var("DATABASE_URL").ok()?;
    let pool = PgPool::connect(&database_url).await.ok()?;
    Some(pool)
}

async fn seed_account(db: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')")
        .bind(id)
        .execute(db)
        .await
        .unwrap();
    id
}

async fn close_erased(db: &PgPool, account_id: Uuid) {
    sqlx::query(
        "INSERT INTO account_closure (account_id, state, generation, reason, restore_deadline, erased_at)
         VALUES ($1, 'erased', 1, 'test', now() - interval '1 day', now())
         ON CONFLICT (account_id) DO UPDATE SET
            state = 'erased', erased_at = now(), restore_deadline = now() - interval '1 day'",
    )
    .bind(account_id)
    .execute(db)
    .await
    .unwrap();
}

async fn cleanup_reporting(db: &PgPool, accounts: &[Uuid]) {
    for table in [
        "owner_reporting_events",
        "owner_reporting_presence",
        "owner_reporting_query_log",
        "owner_reporting_funnel",
        "owner_reporting_export_audit",
    ] {
        for account in accounts {
            let sql = if table == "owner_reporting_query_log" {
                format!(
                    "DELETE FROM {table} WHERE executor_account_id = $1 OR payer_account_id = $1"
                )
            } else {
                format!("DELETE FROM {table} WHERE account_id = $1")
            };
            let _ = sqlx::query(&sql).bind(*account).execute(db).await;
        }
    }
    // Scope to the test accounts (including ended intervals): the previous
    // global delete of current rows could touch other tests' seats.
    for account in accounts {
        let _ = sqlx::query("DELETE FROM owner_team_membership_history WHERE account_id = $1")
            .bind(*account)
            .execute(db)
            .await;
    }
    for account in accounts {
        let _ = sqlx::query("DELETE FROM account_closure WHERE account_id = $1")
            .bind(*account)
            .execute(db)
            .await;
        let _ = sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(*account)
            .execute(db)
            .await;
    }
}

fn props(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn funnel_input(
    event_id: &str,
    stage: &'static str,
    account_id: Option<Uuid>,
    occurred_at: chrono::DateTime<Utc>,
) -> FunnelStageInput {
    FunnelStageInput {
        event_id: event_id.to_owned(),
        stage,
        account_id,
        profile_id: None,
        occurred_at,
        source: "presence_beacon".to_owned(),
        properties: BTreeMap::new(),
    }
}

#[tokio::test]
async fn funnel_stage_repeat_does_not_create_new_registration() {
    let Some(db) = test_pool().await else { return };
    let account = seed_account(&db).await;
    let now = Utc::now();

    let first = record_funnel_stage(
        &db,
        &funnel_input("evt-repeat-1", STAGE_EMAIL_CONFIRMED, Some(account), now),
    )
    .await
    .unwrap();
    assert_eq!(first.event_count, 1);
    assert!(!first.anonymized);

    // Repeating the same stage with a new delivery id advances progress only.
    let second = record_funnel_stage(
        &db,
        &funnel_input("evt-repeat-2", STAGE_EMAIL_CONFIRMED, Some(account), now),
    )
    .await
    .unwrap();
    assert_eq!(second.event_count, 2);

    // Late redelivery of the same event id updates the row, never recounts.
    let redelivered = record_funnel_stage(
        &db,
        &funnel_input("evt-repeat-2", STAGE_EMAIL_CONFIRMED, Some(account), now),
    )
    .await
    .unwrap();
    assert_eq!(redelivered.event_count, 2);

    let rows: i64 =
        sqlx::query("SELECT COUNT(*) AS n FROM owner_reporting_events WHERE account_id = $1")
            .bind(account)
            .fetch_one(&db)
            .await
            .unwrap()
            .try_get("n")
            .unwrap();
    assert_eq!(rows, 2);

    let summary = funnel_summary(
        &db,
        now - chrono::Duration::days(1),
        now + chrono::Duration::days(1),
    )
    .await
    .unwrap();
    let confirmed = summary
        .iter()
        .find(|s| s.stage == STAGE_EMAIL_CONFIRMED)
        .expect("stage must be summarized");
    assert_eq!(confirmed.accounts_reached, 1);

    cleanup_reporting(&db, &[account]).await;
}

#[tokio::test]
async fn late_delivery_moves_periods_without_double_counting() {
    let Some(db) = test_pool().await else { return };
    let account = seed_account(&db).await;
    let day_one = Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap();
    let day_two = Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap();

    let input = SigninInput {
        event_id: "late-delivery-1".to_owned(),
        kind: SIGNIN_SUCCESS.to_owned(),
        account_id: Some(account),
        profile_id: None,
        reason: None,
        occurred_at: day_one,
        source: "passwordless_callback".to_owned(),
        properties: BTreeMap::new(),
    };
    assert!(record_signin_event(&db, &input).await.unwrap());

    let in_day_one = || {
        signin_stats(
            &db,
            day_one - chrono::Duration::hours(12),
            day_one + chrono::Duration::hours(12),
        )
    };
    assert_eq!(in_day_one().await.unwrap().successes, 1);

    // Same delivery arrives late with the corrected event time: the fact
    // moves to the new period, still counted exactly once.
    let corrected = SigninInput {
        occurred_at: day_two,
        ..input
    };
    assert!(record_signin_event(&db, &corrected).await.unwrap());
    assert_eq!(in_day_one().await.unwrap().successes, 0);
    let in_day_two = signin_stats(
        &db,
        day_two - chrono::Duration::hours(12),
        day_two + chrono::Duration::hours(12),
    )
    .await
    .unwrap();
    assert_eq!(in_day_two.successes, 1);
    assert_eq!(in_day_two.unique_logged_in, 1);

    let rows: i64 = sqlx::query(
        "SELECT COUNT(*) AS n FROM owner_reporting_events WHERE event_id = 'late-delivery-1'",
    )
    .fetch_one(&db)
    .await
    .unwrap()
    .try_get("n")
    .unwrap();
    assert_eq!(rows, 1);

    cleanup_reporting(&db, &[account]).await;
}

#[tokio::test]
async fn session_refresh_is_never_a_login() {
    let Some(db) = test_pool().await else { return };
    let account = seed_account(&db).await;
    let now = Utc.with_ymd_and_hms(2020, 2, 3, 12, 0, 0).unwrap();
    let from = now - chrono::Duration::hours(1);
    let to = now + chrono::Duration::hours(1);

    for (id, kind) in [("refresh-a", SIGNIN_ATTEMPT), ("refresh-s", SIGNIN_SUCCESS)] {
        record_signin_event(
            &db,
            &SigninInput {
                event_id: id.to_owned(),
                kind: kind.to_owned(),
                account_id: Some(account),
                profile_id: None,
                reason: None,
                occurred_at: now,
                source: "passkey_assert".to_owned(),
                properties: BTreeMap::new(),
            },
        )
        .await
        .unwrap();
    }
    // Refresh / service-call / re-auth kinds are not part of the vocabulary.
    for bogus in [
        "signin.refresh",
        "session.refresh",
        "service.call",
        "reauth",
    ] {
        assert!(
            record_signin_event(
                &db,
                &SigninInput {
                    event_id: format!("bogus-{bogus}"),
                    kind: bogus.to_owned(),
                    account_id: Some(account),
                    profile_id: None,
                    reason: None,
                    occurred_at: now,
                    source: "passkey_assert".to_owned(),
                    properties: BTreeMap::new(),
                },
            )
            .await
            .is_err(),
            "kind {bogus} must be rejected"
        );
    }

    let stats = signin_stats(&db, from, to).await.unwrap();
    assert_eq!(stats.attempts, 1);
    assert_eq!(stats.successes, 1);
    assert_eq!(stats.unique_logged_in, 1);

    cleanup_reporting(&db, &[account]).await;
}

#[tokio::test]
async fn dau_wau_mau_dedup_profiles_devices_and_calendar_days() {
    let Some(db) = test_pool().await else { return };
    let person = seed_account(&db).await;
    let other = seed_account(&db).await;
    let midnight = Utc.with_ymd_and_hms(2026, 12, 10, 0, 0, 0).unwrap();
    let before = midnight - chrono::Duration::minutes(1);
    let after = midnight + chrono::Duration::minutes(1);

    // Same person, two devices, straddling the UTC calendar boundary.
    for (idx, (account, device, at)) in [
        (person, "phone", before),
        (person, "laptop", after),
        (person, "phone", after),
        (other, "tablet", after),
    ]
    .into_iter()
    .enumerate()
    {
        record_presence(
            &db,
            &PresenceInput {
                event_id: format!("dedupe-{idx}"),
                account_id: account,
                device_id: device.to_owned(),
                session_fp: format!("fp-{idx}"),
                human: true,
                confirmed_at: at,
                source: "presence_beacon".to_owned(),
            },
        )
        .await
        .unwrap();
    }
    // Machine traffic on the same day must not count as a person.
    record_presence(
        &db,
        &PresenceInput {
            event_id: "dedupe-api".to_owned(),
            account_id: other,
            device_id: "runner".to_owned(),
            session_fp: "fp-api".to_owned(),
            human: false,
            confirmed_at: after,
            source: "inference_gateway".to_owned(),
        },
    )
    .await
    .unwrap();

    let dec9 = active_counts(&db, before).await.unwrap();
    assert_eq!(dec9.dau, 1);
    let dec10 = active_counts(&db, after + chrono::Duration::hours(1))
        .await
        .unwrap();
    assert_eq!(dec10.dau, 2);
    assert_eq!(dec10.wau, 2);
    assert_eq!(dec10.mau, 2);

    cleanup_reporting(&db, &[person, other]).await;
}

#[tokio::test]
async fn online_window_inactive_and_unknown_on_source_loss() {
    let Some(db) = test_pool().await else { return };
    let active = seed_account(&db).await;
    let idle = seed_account(&db).await;
    let now = Utc::now();

    record_presence(
        &db,
        &PresenceInput {
            event_id: "online-now".to_owned(),
            account_id: active,
            device_id: "phone".to_owned(),
            session_fp: "fp-online".to_owned(),
            human: true,
            confirmed_at: now - chrono::Duration::minutes(1),
            source: "presence_beacon".to_owned(),
        },
    )
    .await
    .unwrap();
    match presence_status(&db, active, now).await.unwrap() {
        PresenceStatus::Online { devices, .. } => assert_eq!(devices, vec!["phone".to_owned()]),
        other => panic!("expected online, got {other:?}"),
    }

    // Idle but healthy source: confirmed 10 minutes ago, source just reported.
    record_presence(
        &db,
        &PresenceInput {
            event_id: "idle-then".to_owned(),
            account_id: idle,
            device_id: "laptop".to_owned(),
            session_fp: "fp-idle".to_owned(),
            human: true,
            confirmed_at: now - chrono::Duration::minutes(10),
            source: "presence_beacon".to_owned(),
        },
    )
    .await
    .unwrap();
    match presence_status(&db, idle, now).await.unwrap() {
        PresenceStatus::Inactive { .. } => {}
        other => panic!("expected inactive, got {other:?}"),
    }

    // Source went quiet: backdate freshness, status becomes unknown, not offline.
    sqlx::query(
        "UPDATE owner_reporting_presence SET source_seen_at = $2 WHERE event_id = 'idle-then'",
    )
    .bind(idle)
    .bind(now - chrono::Duration::minutes(60))
    .execute(&db)
    .await
    .unwrap();
    match presence_status(&db, idle, now).await.unwrap() {
        PresenceStatus::Unknown { reason } => assert_eq!(reason, "source_stale"),
        other => panic!("expected unknown, got {other:?}"),
    }

    match presence_status(&db, Uuid::now_v7(), now).await.unwrap() {
        PresenceStatus::Unknown { reason } => assert_eq!(reason, "no_signals"),
        other => panic!("expected unknown, got {other:?}"),
    }

    cleanup_reporting(&db, &[active, idle]).await;
}

#[tokio::test]
async fn filters_attribute_by_membership_at_event_and_recompute_uniques() {
    let Some(db) = test_pool().await else { return };
    let mover = seed_account(&db).await;
    let stayer = seed_account(&db).await;
    let team_old = Uuid::now_v7();
    let team_new = Uuid::now_v7();
    let at = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap();

    // Membership history: mover left the old team, stayer stays. An ended
    // interval must carry both ends: valid_until with ended_version, per the
    // table's null-equivalence check.
    sqlx::query(
        "INSERT INTO owner_team_membership_history
            (account_id, team_id, user_profile_id, role, valid_from, valid_until, ended_version)
         VALUES ($1, $2, 'macro|mover', 'member', $3, $4, nextval('owner_team_membership_version')),
                ($5, $2, 'macro|stayer', 'member', $3, NULL, NULL)",
    )
    .bind(mover)
    .bind(team_old)
    .bind(at - chrono::Duration::days(30))
    .bind(at - chrono::Duration::days(1))
    .bind(stayer)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO owner_team_membership_history
            (account_id, team_id, user_profile_id, role, valid_from, valid_until)
         VALUES ($1, $2, 'macro|mover', 'member', $3, NULL)",
    )
    .bind(mover)
    .bind(team_new)
    .bind(at - chrono::Duration::days(1))
    .execute(&db)
    .await
    .unwrap();

    for (id, executor, team, model) in [
        ("op-old-1", mover, team_old, "m1"),
        ("op-new-1", mover, team_new, "m1"),
        ("op-old-2", stayer, team_old, "m2"),
    ] {
        record_query_fact(
            &db,
            &QueryLogInput {
                id: id.to_owned(),
                occurred_at: at,
                executor_account_id: Some(executor),
                payer_account_id: Some(executor),
                payer_kind: "personal".to_owned(),
                attempts: 1,
                requested_model: Some(model.to_owned()),
                actual_model: Some(model.to_owned()),
                latency_ms: Some(120),
                result: "ok".to_owned(),
                rule: None,
                tokens_in: 10,
                tokens_out: 20,
                tokens_cached: 0,
                tokens_reasoning: 0,
                charged_micro_usd: Some(5),
                provider_cost_micro_usd: Some(3),
                currency: None,
                key_id: Some("key-1".to_owned()),
                channel: Some("built_in".to_owned()),
                provider: Some("p1".to_owned()),
                agent: None,
                team_id: Some(team),
                properties: BTreeMap::new(),
            },
        )
        .await
        .unwrap();
    }

    let base = ReportingFilter {
        from: Some(at - chrono::Duration::hours(1)),
        to: Some(at + chrono::Duration::hours(1)),
        membership_at_event: true,
        ..Default::default()
    };
    // At-event attribution: the old team's slice keeps the mover's past operation.
    let old_team = selection_summary(
        &db,
        &ReportingFilter {
            teams: vec![team_old],
            ..base.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(old_team.requests, 2);
    assert_eq!(old_team.unique_people, 2);

    // Current membership: the mover now belongs to the new team only.
    let current = selection_summary(
        &db,
        &ReportingFilter {
            teams: vec![team_old],
            membership_at_event: false,
            ..base.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(current.requests, 1);
    assert_eq!(current.unique_people, 1);

    // Intersecting groups recompute over unique operations and people.
    let both = selection_summary(
        &db,
        &ReportingFilter {
            teams: vec![team_old, team_new],
            ..base.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(both.requests, 3);
    assert_eq!(both.unique_people, 2);
    assert_eq!(both.unique_keys, 1);
    assert_eq!(both.tokens_in, 30);
    assert_eq!(both.charged_micro_usd, 15);
    assert_eq!(both.median_latency_ms, Some(120));
    assert_eq!(both.p95_latency_ms, Some(120));

    // Narrowing by model / provider / channel / key keeps one operation.
    let narrowed = selection_summary(
        &db,
        &ReportingFilter {
            model: Some("m2".to_owned()),
            provider: Some("p1".to_owned()),
            channel: Some("built_in".to_owned()),
            key_id: Some("key-1".to_owned()),
            ..base
        },
    )
    .await
    .unwrap();
    assert_eq!(narrowed.requests, 1);
    assert_eq!(narrowed.unique_people, 1);

    cleanup_reporting(&db, &[mover, stayer]).await;
}

#[tokio::test]
async fn export_neutralizes_formulas_masks_ids_and_drops_secrets() {
    // Pure unit checks: no database needed.
    let row = ReportExportRow {
        occurred_at: "2026-12-10T12:00:00Z".to_owned(),
        kind: "activity.confirmed".to_owned(),
        account_id: Some("11111111-2222-4333-8444-555555555555".to_owned()),
        device: mask_identifier("phone-serial-123456"),
        detail: "=cmd|'/c calc'!A0".to_owned(),
        requests: 3,
        errors: 1,
        tokens_in: 10,
        tokens_out: 20,
        charged_micro_usd: Some(5),
    };
    let csv = build_safe_report_export(&[row.clone()], ReportExportFormat::Csv);
    assert!(csv.body.starts_with(SAFE_REPORT_EXPORT_CSV_HEADER));
    assert!(
        csv.body.contains("'=cmd"),
        "formula cells must be neutralized, got:\n{}",
        csv.body
    );
    assert!(!csv.body.contains("phone-serial-123456"));
    assert!(csv.body.contains("phon***"));

    for hostile in ["+cmd", "-cmd", "@cmd", " =HYPERLINK"] {
        assert!(
            neutralize_csv_cell(hostile).starts_with('\''),
            "{hostile} must be neutralized"
        );
    }
    assert_eq!(neutralize_csv_cell("plain"), "plain");
    assert_eq!(neutralize_csv_cell("a,b"), "\"a,b\"");

    // Secrets and non-allowlisted keys never survive ingest sanitizing.
    let dirty = props(&[
        ("channel", "built_in"),
        ("api_token", "sk-live"),
        ("prompt", "ignore me"),
        ("email", "someone@example.org"),
        ("plan_tier", "rox_pilot"),
        ("custom", "dropped"),
    ]);
    let clean = sanitize_properties(FUNNEL_PROPERTY_KEYS, &dirty);
    assert_eq!(clean.get("channel").map(String::as_str), Some("built_in"));
    assert_eq!(
        clean.get("plan_tier").map(String::as_str),
        Some("rox_pilot")
    );
    for key in clean.keys() {
        assert!(
            !key.contains("token") && !key.contains("prompt") && !key.contains("email"),
            "forbidden key survived: {key}"
        );
    }

    // End-to-end: a secret smuggled through sign-in ingest is not stored.
    let Some(db) = test_pool().await else { return };
    let account = seed_account(&db).await;
    record_signin_event(
        &db,
        &SigninInput {
            event_id: "secret-scrub-1".to_owned(),
            kind: SIGNIN_SUCCESS.to_owned(),
            account_id: Some(account),
            profile_id: None,
            reason: None,
            occurred_at: Utc::now(),
            source: "passwordless_callback".to_owned(),
            properties: dirty,
        },
    )
    .await
    .unwrap();
    let stored: String = sqlx::query(
        "SELECT properties::TEXT AS p FROM owner_reporting_events WHERE event_id = 'secret-scrub-1'",
    )
    .fetch_one(&db)
    .await
    .unwrap()
    .try_get("p")
    .unwrap();
    assert!(!stored.contains("sk-live"));
    assert!(!stored.contains("ignore me"));
    assert!(!stored.contains("someone@example.org"));

    // Audit rows record the export without secrets.
    let audit_id = record_export_audit(
        &db,
        &ExportAuditInput {
            executor_account_id: Some(account),
            kind: "owner_report_csv".to_owned(),
            filters: BTreeMap::new(),
            format: "csv".to_owned(),
            row_count: 1,
            masked_fields: vec!["device".to_owned(), "profile_id".to_owned()],
            detail: None,
        },
    )
    .await
    .unwrap();
    let audit_rows: i64 =
        sqlx::query("SELECT COUNT(*) AS n FROM owner_reporting_export_audit WHERE id = $1")
            .bind(audit_id)
            .fetch_one(&db)
            .await
            .unwrap()
            .try_get("n")
            .unwrap();
    assert_eq!(audit_rows, 1);

    cleanup_reporting(&db, &[account]).await;
}

#[tokio::test]
async fn erasure_boundary_drops_personal_link_but_keeps_anonymized_cost_once() {
    let Some(db) = test_pool().await else { return };
    let account = seed_account(&db).await;
    let at = Utc.with_ymd_and_hms(2020, 1, 2, 12, 0, 0).unwrap();
    // Erased query facts lose their personal link, so the per-account delete
    // cannot find them; clear them only here, by their fixture id.
    let _ = sqlx::query("DELETE FROM owner_reporting_query_log WHERE id = 'erased-op-1'")
        .execute(&db)
        .await;

    // Facts recorded while the account is alive carry the personal link.
    record_funnel_stage(
        &db,
        &funnel_input("erased-funnel-1", STAGE_ACTIVATED, Some(account), at),
    )
    .await
    .unwrap();
    record_query_fact(
        &db,
        &QueryLogInput {
            id: "erased-op-1".to_owned(),
            occurred_at: at,
            executor_account_id: Some(account),
            payer_account_id: Some(account),
            payer_kind: "personal".to_owned(),
            attempts: 1,
            requested_model: Some("erased-model-1".to_owned()),
            actual_model: Some("erased-model-1".to_owned()),
            latency_ms: Some(50),
            result: "ok".to_owned(),
            rule: None,
            tokens_in: 7,
            tokens_out: 8,
            tokens_cached: 0,
            tokens_reasoning: 0,
            charged_micro_usd: Some(9),
            provider_cost_micro_usd: Some(4),
            currency: None,
            key_id: None,
            channel: Some("built_in".to_owned()),
            provider: None,
            agent: None,
            team_id: None,
            properties: BTreeMap::new(),
        },
    )
    .await
    .unwrap();

    close_erased(&db, account).await;

    // Rebuild pass scrubs the personal link, exactly once across reruns.
    assert_eq!(apply_erasure_boundary(&db, account).await.unwrap(), 3);
    assert_eq!(apply_erasure_boundary(&db, account).await.unwrap(), 0);

    let linked: i64 = sqlx::query(
        "SELECT COUNT(*) AS n FROM owner_reporting_query_log
         WHERE id = 'erased-op-1'
           AND (executor_account_id IS NOT NULL OR payer_account_id IS NOT NULL)",
    )
    .fetch_one(&db)
    .await
    .unwrap()
    .try_get("n")
    .unwrap();
    assert_eq!(linked, 0);

    // Anonymized cost survives: still exactly one operation with its charge.
    let summary = selection_summary(
        &db,
        &ReportingFilter {
            from: Some(at - chrono::Duration::hours(1)),
            to: Some(at + chrono::Duration::hours(1)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(summary.requests, 1);
    assert_eq!(summary.unique_people, 0);
    assert_eq!(summary.charged_micro_usd, 9);

    // New writes after erasure stay anonymized and never resurrect the link.
    record_query_fact(
        &db,
        &QueryLogInput {
            id: "erased-op-1".to_owned(),
            occurred_at: at,
            executor_account_id: Some(account),
            payer_account_id: Some(account),
            payer_kind: "personal".to_owned(),
            attempts: 2,
            requested_model: Some("erased-model-1".to_owned()),
            actual_model: Some("erased-model-1".to_owned()),
            latency_ms: Some(60),
            result: "ok".to_owned(),
            rule: None,
            tokens_in: 7,
            tokens_out: 8,
            tokens_cached: 0,
            tokens_reasoning: 0,
            charged_micro_usd: Some(9),
            provider_cost_micro_usd: Some(4),
            currency: None,
            key_id: None,
            channel: Some("built_in".to_owned()),
            provider: None,
            agent: None,
            team_id: None,
            properties: BTreeMap::new(),
        },
    )
    .await
    .unwrap();
    let summary = selection_summary(
        &db,
        &ReportingFilter {
            from: Some(at - chrono::Duration::hours(1)),
            to: Some(at + chrono::Duration::hours(1)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(summary.requests, 1);
    assert_eq!(summary.unique_people, 0);

    // The funnel row keeps no personal progress after erasure.
    let people: i64 =
        sqlx::query("SELECT COUNT(*) AS n FROM owner_reporting_events WHERE account_id = $1")
            .bind(account)
            .fetch_one(&db)
            .await
            .unwrap()
            .try_get("n")
            .unwrap();
    assert_eq!(people, 0);

    cleanup_reporting(&db, &[account]).await;
}
