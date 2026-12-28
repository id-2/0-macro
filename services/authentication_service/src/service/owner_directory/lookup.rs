use super::{ChangeError, PgConnection, Uuid, Value, bots, json, people};
use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::service::account_state;
use crate::service::provisioning::load_provisioning_flags;

#[derive(Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum View {
    #[default]
    Accounts,
    Companies,
    History,
    Assignments,
    Invitations,
    Usage,
    /// What bots spent on their own, apart from chats with them.
    BotsSpend,
    AccountStateBackfill,
    /// Sign-ins and devices of one account.
    Activity,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    #[serde(default)]
    view: View,
    account_id: Option<Uuid>,
    company_id: Option<i32>,
    search: Option<String>,
    from: Option<DateTime<Utc>>,
    until: Option<DateTime<Utc>>,
    rox_user_id: Option<Uuid>,
    agent_account_id: Option<Uuid>,
    key_id: Option<Uuid>,
    model: Option<String>,
    assignment_id: Option<Uuid>,
    window_hours: Option<i64>,
    limit: Option<i64>,
    offset: Option<i64>,
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let q: Query = serde_json::from_value(query).map_err(|_| ChangeError::Invalid)?;
    let limit = q.limit.unwrap_or(25);
    let offset = q.offset.unwrap_or(0);
    let search = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let has_period = q.from.is_some() || q.until.is_some();
    let usage_filters = q.rox_user_id.is_some()
        || q.agent_account_id.is_some()
        || q.key_id.is_some()
        || q.model.is_some()
        || q.assignment_id.is_some();
    if !(1..=100).contains(&limit)
        || offset < 0
        || offset.checked_add(limit).is_none()
        || search.is_some_and(|s| s.len() > 320 || s.chars().any(char::is_control))
        || (has_period && !matches!(q.view, View::Usage | View::BotsSpend))
        || (usage_filters && q.view != View::Usage)
        || (q.view == View::BotsSpend
            && (q.account_id.is_some() || q.company_id.is_some() || search.is_some()))
        || (q.window_hours.is_some() && q.view != View::Activity)
        || q.from
            .zip(q.until)
            .is_some_and(|(from, until)| from >= until)
        || q.model
            .as_deref()
            .is_some_and(|s| s.is_empty() || s.len() > 256 || s.chars().any(char::is_control))
    {
        return Err(ChangeError::Invalid);
    }
    if q.view == View::Activity {
        let account_id = q.account_id.ok_or(ChangeError::Invalid)?;
        return people::activity(conn, account_id, q.window_hours).await;
    }
    if q.view == View::BotsSpend {
        return bots::spend(conn, q.from, q.until).await;
    }
    let size = limit + 1;
    let mut items = match q.view {
        View::Accounts => {
            let mut items = accounts(conn, q.account_id, q.company_id, search, size, offset).await?;
            if let (Some(id), [item]) = (q.account_id, items.as_mut_slice()) {
                item["assignments"] = Value::Array(assignments(conn, id, 10, 0).await?);
            }
            people::describe(conn, &mut items).await?;
            let flags = load_provisioning_flags();
            for item in &mut items {
                let Some(account_id) = item
                    .get("account_id")
                    .and_then(Value::as_str)
                    .and_then(|raw| Uuid::parse_str(raw).ok())
                else {
                    continue;
                };
                let state = account_state::read_account_state_in(conn, account_id, flags)
                    .await
                    .map_err(state_error)?;
                if let Some(state) = state {
                    item["state"] = serde_json::to_value(state)
                        .map_err(|_| ChangeError::Invalid)?;
                }
            }
            items
        }
        View::AccountStateBackfill
            if q.account_id.is_none() && q.company_id.is_none() && search.is_none() =>
        {
            let latest_run: Option<Value> = sqlx::query_scalar(
                r#"
                SELECT jsonb_build_object(
                    'run_id', id,
                    'mode', mode,
                    'status', status,
                    'cursor', cursor,
                    'scanned_count', scanned_count,
                    'linked_count', linked_count,
                    'created_account_count', created_account_count,
                    'agent_account_count', agent_account_count,
                    'classified_count', classified_count,
                    'unresolved_count', unresolved_count,
                    'error', error,
                    'started_at', started_at,
                    'updated_at', updated_at,
                    'completed_at', completed_at
                )
                FROM account_state_backfill_runs
                ORDER BY started_at DESC
                LIMIT 1
                "#,
            )
            .fetch_optional(&mut *conn)
            .await?;
            let findings: Vec<Value> = match latest_run
                .as_ref()
                .and_then(|run| run.get("run_id"))
                .and_then(Value::as_str)
                .and_then(|raw| Uuid::parse_str(raw).ok())
            {
                Some(run_id) => {
                    sqlx::query_scalar(
                        r#"
                        SELECT jsonb_build_object(
                            'seq', seq,
                            'subject_kind', subject_kind,
                            'subject_id', subject_id,
                            'finding', finding,
                            'detail', detail,
                            'created_at', created_at
                        )
                        FROM account_state_backfill_findings
                        WHERE run_id = $1
                        ORDER BY seq ASC
                        LIMIT 200
                        "#,
                    )
                    .bind(run_id)
                    .fetch_all(&mut *conn)
                    .await?
                }
                None => Vec::new(),
            };
            vec![json!({"latest_run": latest_run, "findings": findings})]
        }
        View::Usage if search.is_none() => usage(conn, &q, size, offset).await?,
        View::Companies if q.account_id.is_none() => sqlx::query_scalar!(
            r#"SELECT jsonb_build_object('company_id',o.id,'name',o.name,'status',o.status,
                     'members',(SELECT count(DISTINCT p.account_id) FROM owner_directory_profiles p
                                WHERE p.company_id=o.id)) AS "item!"
               FROM "Organization" o WHERE ($1::integer IS NULL OR o.id=$1)
                 AND ($2::text IS NULL OR strpos(lower(o.name),lower($2))>0 OR o.id::text=$2)
               ORDER BY o.id LIMIT $3 OFFSET $4"#,
            q.company_id, search, size, offset,
        ).fetch_all(&mut *conn).await?,
        View::History if search.is_none() => sqlx::query_scalar!(
            r#"SELECT jsonb_build_object('version',version,'account_id',account_id,'rox_user_id',rox_user_id,
                      'primary',is_primary,'company_id',company_id,'email_company_id',email_company_id,
                      'domain_company_id',domain_company_id,'valid_from',valid_from,'valid_until',valid_until) AS "item!"
               FROM owner_profile_history WHERE ($1::uuid IS NULL OR account_id=$1)
                 AND ($2::integer IS NULL OR company_id=$2)
               ORDER BY valid_from DESC, version DESC LIMIT $3 OFFSET $4"#,
            q.account_id, q.company_id, size, offset,
        ).fetch_all(&mut *conn).await?,
        View::Assignments if q.company_id.is_none() && search.is_none() => {
            assignments(conn, q.account_id.ok_or(ChangeError::Invalid)?, size, offset).await?
        }
        View::Invitations if q.company_id.is_none() => sqlx::query_scalar!(
            r#"SELECT jsonb_build_object('invitation_id',invitation_id,'display_name',display_name,
                     'recipient',left(email,1)||'***@'||split_part(email,'@',2),'team_id',team_id,
                     'plan_tier',plan_tier,'account_id',account_id,'created_at',created_at,
                     'ends_at',ends_at,'resolved_at',resolved_at,'sent_at',sent_at,'delivery_state',delivery_state,
                     'signup_verified',signup_account_id IS NOT NULL OR state='accepted',
                     'state',CASE WHEN state='pending' AND ends_at<=now() THEN 'expired' ELSE state END) AS "item!"
               FROM owner_invitations WHERE ($1::uuid IS NULL OR account_id=$1)
                 AND ($2::text IS NULL OR strpos(email,lower($2))>0 OR strpos(lower(display_name),lower($2))>0
                      OR invitation_id::text=$2)
               ORDER BY created_at DESC, invitation_id DESC LIMIT $3 OFFSET $4"#,
            q.account_id, search, size, offset,
        ).fetch_all(&mut *conn).await?,
        _ => return Err(ChangeError::Invalid),
    };
    let next = (items.len() > limit as usize).then_some(offset + limit);
    items.truncate(limit as usize);
    let mut page = json!({"next_offset":next});
    if q.view == View::Usage {
        let mut ids: Vec<Uuid> = items
            .iter()
            .filter_map(|item| item["account_id"].as_str()?.parse().ok())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        page["people"] = people::names(conn, &ids).await?;
    }
    page["items"] = Value::Array(items);
    Ok(page)
}

fn state_error(error: account_state::AccountStateError) -> ChangeError {
    match error {
        account_state::AccountStateError::Database(error) => ChangeError::Database(error),
        _ => ChangeError::Invalid,
    }
}

async fn accounts(
    conn: &mut PgConnection,
    account_id: Option<Uuid>,
    company_id: Option<i32>,
    search: Option<&str>,
    size: i64,
    offset: i64,
) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"WITH page AS (
            SELECT a.id,a.status,a.created_at,a.activated_at,h.normalized,p.display_name
            FROM accounts a
            LEFT JOIN handles h ON h.account_id=a.id AND h.state='active'
            LEFT JOIN public_profiles p ON p.owner_id=a.id AND p.owner_kind='account'
            WHERE ($1::uuid IS NULL OR a.id=$1)
              AND ($2::integer IS NULL OR EXISTS(SELECT FROM owner_directory_profiles d
                                                  WHERE d.account_id=a.id AND d.company_id=$2))
              AND ($3::text IS NULL OR a.id::text=lower($3) OR strpos(lower(p.display_name),lower($3))>0
                   OR strpos(h.normalized||'@rox.one',lower($3))>0
                   OR EXISTS(SELECT FROM account_user_links l JOIN "UserApiKey" k ON k.user_id=l.user_profile_id
                             WHERE l.account_id=a.id AND (k.id::text=lower($3) OR 'api-'||right(k.id::text,8)=lower($3)))
                   OR EXISTS(SELECT FROM provisioning_operations op WHERE op.owner_kind='account'
                             AND op.owner_id=a.id AND op.resource_kind='inference_key' AND op.operation_id::text=lower($3))
                   OR EXISTS(SELECT FROM account_user_links l LEFT JOIN "User" u ON u.id=l.user_profile_id
                             LEFT JOIN rox_user r ON r.id=l.rox_user_id WHERE l.account_id=a.id
                             AND (l.rox_user_id::text=lower($3) OR lower(l.user_profile_id)=lower($3)
                                  OR strpos(lower(u.name),lower($3))>0 OR strpos(lower(u.email),lower($3))>0
                                  OR strpos(lower(r.email),lower($3))>0 OR strpos(lower(r.username),lower($3))>0)))
            ORDER BY a.id LIMIT $4 OFFSET $5
        )
        SELECT jsonb_build_object(
            'account_id',a.id,'status',a.status,'created_at',a.created_at,'activated_at',a.activated_at,
            'handle',a.normalized,'display_name',coalesce(a.display_name,links.primary_name,a.normalized),
            'profiles',coalesce(links.profiles,'[]'::jsonb),'entitlement',to_jsonb(e),
            'company_status',CASE
                WHEN links.company_count>1 THEN 'ambiguous'
                WHEN links.company_count=1 AND evidence.candidates>1 THEN 'conflict'
                WHEN links.company_count=1 THEN 'linked'
                WHEN evidence.candidates>1 THEN 'ambiguous'
                WHEN evidence.candidates=1 THEN 'suggested' ELSE 'none' END,
            'teams',coalesce((SELECT jsonb_agg(DISTINCT tu.team_id ORDER BY tu.team_id)
                              FROM account_user_links l JOIN team_user tu ON tu.user_id=l.user_profile_id
                              WHERE l.account_id=a.id),'[]'::jsonb),
            'passkeys',(SELECT count(*) FROM webauthn_credentials w WHERE w.account_id=a.id AND w.revoked_at IS NULL),
            'application_keys',coalesce((SELECT jsonb_agg(jsonb_build_object('id',k.id,
                                         'label','api-'||right(k.id::text,8)) ORDER BY k.id)
                            FROM account_user_links l JOIN "UserApiKey" k ON k.user_id=l.user_profile_id
                            WHERE l.account_id=a.id),'[]'::jsonb),
            'key_operations',coalesce((SELECT jsonb_agg(jsonb_build_object('operation_id',op.operation_id,
                                       'state',op.state,'kind',op.resource_kind) ORDER BY op.operation_id)
                          FROM provisioning_operations op WHERE op.owner_kind='account' AND op.owner_id=a.id
                          AND op.resource_kind='inference_key'),'[]'::jsonb)
        ) AS "item!"
        FROM page a
        JOIN LATERAL owner_effective_entitlement(a.id,now()) e ON true
        CROSS JOIN LATERAL (
            SELECT count(DISTINCT d.company_id) AS company_count, max(u.name) FILTER (WHERE d.is_primary) AS primary_name,
                   jsonb_agg(jsonb_build_object('rox_user_id',d.rox_user_id,'primary',d.is_primary,
                       'name',u.name,'email_hint',left(u.email,1)||'***@'||split_part(u.email,'@',2),
                       'company_id',d.company_id,'company_name',o.name,'email_company_id',d.email_company_id,
                       'domain_company_id',d.domain_company_id) ORDER BY d.is_primary DESC,d.user_profile_id) AS profiles
            FROM owner_directory_profiles d LEFT JOIN "User" u ON u.id=d.user_profile_id
            LEFT JOIN "Organization" o ON o.id=d.company_id WHERE d.account_id=a.id
        ) links
        CROSS JOIN LATERAL (
            SELECT count(DISTINCT candidate) AS candidates FROM owner_directory_profiles d
            CROSS JOIN LATERAL unnest(ARRAY[d.company_id,d.email_company_id,d.domain_company_id]) AS x(candidate)
            WHERE d.account_id=a.id
        ) evidence
        ORDER BY a.id"#,
        account_id, company_id, search, size, offset,
    ).fetch_all(conn).await
}

// Never attribute an unbound legacy event by today's email, subscription or
// company. Current membership is returned alongside, not used to filter history.
async fn usage(
    conn: &mut PgConnection,
    q: &Query,
    size: i64,
    offset: i64,
) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
                 'usage_id',u.id,'occurred_at',u.created_at,'model',u.model,
                 'input_tokens',u.input_tokens,'output_tokens',u.output_tokens,
                 'cache_read_tokens',u.cache_read_input_tokens,'cache_write_tokens',u.cache_write_input_tokens,
                 'cost_usd',u.total,'count_usage',u.count_usage,'key_id',u.agent_api_key_id,
                 'account_id',h.account_id,'rox_user_id',h.rox_user_id,'agent_account_id',agent.account_id,
                 'company_id',h.company_id,'current_company_id',current_link.company_id,
                 'assignment_id',g.assignment_id,'manual_plan_tier',g.plan_tier) AS "item!"
           FROM ai_usage u
           LEFT JOIN owner_profile_history h ON h.user_profile_id=u.user_id
               AND h.valid_from<=u.created_at AND (h.valid_until IS NULL OR u.created_at<h.valid_until)
           LEFT JOIN owner_profile_history agent ON agent.user_profile_id=u.agent_user_id
               AND agent.valid_from<=u.created_at AND (agent.valid_until IS NULL OR u.created_at<agent.valid_until)
           LEFT JOIN owner_directory_profiles current_link ON current_link.account_id=h.account_id
               AND current_link.user_profile_id=h.user_profile_id
           LEFT JOIN owner_plan_assignments g ON g.account_id=h.account_id
               AND greatest(g.starts_at,g.created_at)<=u.created_at AND u.created_at<least(g.ends_at,g.revoked_at)
           WHERE ($1::uuid IS NULL OR h.account_id=$1) AND ($2::integer IS NULL OR h.company_id=$2)
             AND ($3::timestamptz IS NULL OR u.created_at>=$3) AND ($4::timestamptz IS NULL OR u.created_at<$4)
             AND ($5::uuid IS NULL OR h.rox_user_id=$5) AND ($6::uuid IS NULL OR agent.account_id=$6)
             AND ($7::uuid IS NULL OR u.agent_api_key_id=$7) AND ($8::text IS NULL OR u.model=$8)
             AND ($9::uuid IS NULL OR g.assignment_id=$9)
           ORDER BY u.created_at DESC, u.id DESC LIMIT $10 OFFSET $11"#,
        q.account_id, q.company_id, q.from, q.until, q.rox_user_id, q.agent_account_id,
        q.key_id, q.model.as_deref(), q.assignment_id, size, offset,
    ).fetch_all(conn).await
}

async fn assignments(
    conn: &mut PgConnection,
    id: Uuid,
    size: i64,
    offset: i64,
) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT jsonb_build_object('assignment_id',g.assignment_id,'account_id',g.account_id,
                     'plan_tier',g.plan_tier,'starts_at',g.starts_at,'ends_at',g.ends_at,'created_at',g.created_at,
                     'revoked_at',g.revoked_at,'reason',a.reason,'revoke_reason',r.reason) AS "item!"
           FROM owner_plan_assignments g
           LEFT JOIN owner_audit_events a ON a.command_id=g.assignment_id AND a.phase='result' AND a.outcome='applied'
           LEFT JOIN owner_audit_events r ON r.command_id=g.revoke_command_id AND r.phase='result' AND r.outcome='applied'
           WHERE g.account_id=$1 ORDER BY g.starts_at DESC, g.assignment_id DESC LIMIT $2 OFFSET $3"#,
        id, size, offset,
    ).fetch_all(conn).await
}
