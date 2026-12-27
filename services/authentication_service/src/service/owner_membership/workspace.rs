use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use user_quota::storage_quota::{
    ContributorCapacityInput, StorageQuotaError, compute_team_allocation_plan, leave_team_in_tx,
    team_available_bytes, team_summary_in_tx,
};
use uuid::Uuid;

use super::ChangeError;
use crate::service::owner_directory;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    team_id: Option<Uuid>,
    account_id: Option<Uuid>,
    /// Part of a team's name, or its whole id. Lists teams only.
    search: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

fn quota_error(error: StorageQuotaError) -> ChangeError {
    match error {
        StorageQuotaError::Database(error) => ChangeError::Database(error),
        _ => ChangeError::Conflict,
    }
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let query = Query::deserialize(query).map_err(|_| ChangeError::Invalid)?;
    let limit = query.limit.unwrap_or(25);
    let offset = query.offset.unwrap_or(0);
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if !(1..=100).contains(&limit)
        || offset < 0
        || offset.checked_add(limit).is_none()
        || (query.team_id.is_some() && (query.account_id.is_some() || search.is_some()))
        || search.is_some_and(|s| s.len() > 320 || s.chars().any(char::is_control))
    {
        return Err(ChangeError::Invalid);
    }
    let Some(team) = query.team_id else {
        let mut teams = sqlx::query_scalar!(
            r#"SELECT jsonb_build_object('team_id',t.id,'name',t.name,'archived',t.archived_at IS NOT NULL,
                    'owner_account_id',t.owner_account_id,'version',t.version,
                    'owner_conflict',t.archived_at IS NULL AND t.owner_account_id IS NULL,
                    'membership_conflict',t.membership_conflict,
                    'member_count',(SELECT count(*) FROM team_user m WHERE m.team_id=t.id)) AS "team!"
               FROM owner_workspace_state t
               WHERE ($1::uuid IS NULL OR EXISTS (SELECT 1 FROM owner_team_membership_history h
                    WHERE h.team_id=t.id AND h.account_id=$1)
                  OR EXISTS (SELECT 1 FROM owner_team_membership_conflicts c
                    WHERE c.team_id=t.id AND c.account_id=$1))
                 AND ($4::text IS NULL OR t.id::text=lower($4) OR strpos(lower(t.name),lower($4))>0)
               ORDER BY t.archived_at NULLS FIRST,t.id DESC LIMIT $2 OFFSET $3"#,
            query.account_id,limit+1,offset,search
        ).fetch_all(conn).await?;
        let next = (teams.len() > limit as usize).then_some(offset + limit);
        teams.truncate(limit as usize);
        return Ok(json!({"teams":teams,"next_offset":next}));
    };

    // Bound each collection independently, with stable tie breakers. Never return a
    // private profile key, invitation address or code, application note or job text.
    let mut data = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
              'team_id',t.id,'name',t.name,'version',t.version,
              'owner_account_id',t.owner_account_id,'archived',t.archived_at IS NOT NULL,
              'owner_conflict',t.archived_at IS NULL AND t.owner_account_id IS NULL,
              'membership_conflict',t.membership_conflict,
              'members',ARRAY(
                  SELECT jsonb_build_object('account_id',l.account_id,'subject',u.rox_user_id,
                     'role',m.team_role,'agent',u."isAgent",'crm_access',m.crm_access,
                     'active',a.status='active','membership_conflict',EXISTS (
                         SELECT 1 FROM owner_team_membership_conflicts c WHERE c.account_id=l.account_id))
                  FROM team_user m JOIN "User" u ON u.id=m.user_id
                  LEFT JOIN account_user_links l ON l.user_profile_id=m.user_id
                  LEFT JOIN accounts a ON a.id=l.account_id
                  WHERE m.team_id=t.id ORDER BY m.team_role DESC,m.user_id LIMIT $2 OFFSET $3),
              'invites',ARRAY(
                  SELECT jsonb_build_object('invite_id',i.id,'role',i.team_role,'created_at',i.created_at,
                      'delivery',(SELECT CASE WHEN o.published_at IS NULL THEN 'queued' ELSE 'sent' END
                          FROM domain_outbox o WHERE o.id=i.id AND o.event_type='team.invite.notification'))
                  FROM team_invite i WHERE i.team_id=t.id ORDER BY i.id DESC LIMIT $2 OFFSET $3),
              'applications',ARRAY(
                  SELECT jsonb_build_object('application_id',a.id,'account_id',a.account_id,'created_at',a.created_at)
                  FROM team_join_applications a WHERE a.team_id=t.id AND a.status='pending'
                  ORDER BY a.created_at,a.id LIMIT $2 OFFSET $3),
              'channels',ARRAY(
                  SELECT jsonb_build_object('channel_id',c.id,'name',c.name,'auto_join',c.auto_join_team,
                    'published',EXISTS(SELECT 1 FROM published_channels p WHERE p.owner_kind='team'
                     AND p.owner_id=t.id AND p.channel_id=c.id AND p.published_at IS NOT NULL AND p.unpublished_at IS NULL))
                  FROM comms_channels c WHERE c.team_id=t.id ORDER BY c.id LIMIT $2 OFFSET $3),
              'published_channels',ARRAY(
                  SELECT jsonb_build_object('channel_id',p.channel_id,'title',p.title,'subscription_policy',p.subscription_policy)
                  FROM published_channels p WHERE p.owner_kind='team' AND p.owner_id=t.id
                    AND p.published_at IS NOT NULL AND p.unpublished_at IS NULL ORDER BY p.id LIMIT $2 OFFSET $3),
              'agents',ARRAY(
                  SELECT jsonb_build_object('agent_id',u.rox_user_id,'creator_account_id',l.account_id,
                    'activity',activity.kind,'member',m.user_id IS NOT NULL)
                  FROM team_agents a JOIN "User" u ON u.id=a.user_id
                  LEFT JOIN account_user_links l ON l.user_profile_id=a.created_by
                  LEFT JOIN team_agent_activity activity ON activity.user_id=a.user_id
                  LEFT JOIN team_user m ON m.user_id=a.user_id AND m.team_id=t.id
                  WHERE a.team_id=t.id ORDER BY a.user_id LIMIT $2 OFFSET $3),
              'orphaned_jobs',ARRAY(
                  SELECT jsonb_build_object('agent_id',j.agent_id,'job_id',j.job_id,'status',j.status)
                  FROM owner_team_open_jobs j WHERE j.team_id=t.id AND j.orphaned
                  ORDER BY j.agent_user_id,j.job_id LIMIT $2 OFFSET $3),
              'history',ARRAY(
                  SELECT jsonb_build_object('account_id',h.account_id,'role',h.role,'version',h.version,
                     'valid_from',h.valid_from,'valid_until',h.valid_until,'ended_version',h.ended_version)
                  FROM owner_team_membership_history h WHERE h.team_id=t.id ORDER BY h.version DESC LIMIT $2 OFFSET $3)
            ) AS "workspace!"
            FROM owner_workspace_state t
            WHERE t.id=$1"#,
        team,limit+1,offset
    ).fetch_optional(&mut *conn).await?.ok_or(ChangeError::Missing)?;
    let mut next_offset = None;
    for value in data
        .as_object_mut()
        .ok_or(ChangeError::Conflict)?
        .values_mut()
    {
        if let Some(items) = value.as_array_mut()
            && items.len() > limit as usize
        {
            items.truncate(limit as usize);
            next_offset = Some(offset + limit);
        }
    }
    data["next_offset"] = json!(next_offset);
    let mut people: Vec<Uuid> = ["members", "applications"]
        .iter()
        .flat_map(|list| data[*list].as_array().into_iter().flatten())
        .map(|item| &item["account_id"])
        .chain([&data["owner_account_id"]])
        .filter_map(|id| id.as_str()?.parse().ok())
        .collect();
    people.sort_unstable();
    people.dedup();
    data["people"] = owner_directory::names(conn, &people).await?;
    data["drive"] = match team_summary_in_tx(conn, team).await {
        Ok(summary) => {
            let mut drive = json!(summary);
            drive["writable"] = json!(data["archived"] == false && summary.available_bytes > 0);
            drive
        }
        Err(StorageQuotaError::OwnerNotFound(_)) => {
            json!({"writable":false,"status":"not_provisioned"})
        }
        Err(error) => return Err(quota_error(error)),
    };
    // A current-only join would move all past usage to a user's new workspace.
    data["usage"] = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object('operations',count(*),'input_tokens',COALESCE(sum(u.input_tokens),0),
                  'output_tokens',COALESCE(sum(u.output_tokens),0)) AS "usage!"
           FROM owner_team_membership_history h JOIN owner_profile_history p ON p.account_id=h.account_id
           JOIN ai_usage u ON u.user_id=p.user_profile_id AND u.count_usage
                AND u.created_at>=p.valid_from AND (p.valid_until IS NULL OR u.created_at<p.valid_until)
                AND u.created_at>=h.valid_from AND (h.valid_until IS NULL OR u.created_at<h.valid_until)
           WHERE h.team_id=$1"#,
        team
    ).fetch_one(conn).await?;
    Ok(data)
}

async fn pending_owner_invites(
    conn: &mut PgConnection,
    team: Uuid,
) -> Result<Vec<Uuid>, ChangeError> {
    // Signup and resend lock the invitation before reaching the team. We
    // already hold the team, so a busy invite must invalidate this attempt,
    // not wait in the opposite order. The team lock prevents new invites.
    sqlx::query_scalar!(
        "SELECT invitation_id FROM owner_invitations
         WHERE team_id=$1 AND state='pending' ORDER BY invitation_id FOR UPDATE NOWAIT",
        team
    )
    .fetch_all(conn)
    .await
    .map_err(super::lock_error)
}

// None denotes the whole workspace. Plan using the quota engine's allocation rule,
// including reserved bytes, without withdrawing consent in the preview transaction.
pub(super) async fn departure(
    conn: &mut PgConnection,
    team: Uuid,
    leaving: Option<(Uuid, &str, bool)>,
    before: &mut Value,
    after: &mut Value,
) -> Result<(), ChangeError> {
    let user = leaving.map(|(_, profile, _)| profile);
    let withdrawal = leaving.and_then(|(account, _, withdraw)| withdraw.then_some(account));
    if leaving.is_none() {
        // Deleting seats also locks their linked accounts via the history
        // trigger. Signup/recovery can hold one while waiting for this team.
        sqlx::query!(
            "SELECT FROM team_user m
             JOIN account_user_links l ON l.user_profile_id=m.user_id
             JOIN accounts a ON a.id=l.account_id
             WHERE m.team_id=$1 ORDER BY a.id FOR UPDATE OF a NOWAIT",
            team
        )
        .execute(&mut *conn)
        .await
        .map_err(super::lock_error)?;
        let pending = pending_owner_invites(conn, team).await?;
        before["pending_owner_invites"] = json!(pending.len());
        before["pending_owner_invite_ids"] = json!(pending);
        // New invites need a key-share lock on the team via their foreign key.
        // Lock existing rows too, since a legacy cancellation only locks the invite.
        let open_invites = sqlx::query_scalar!(
            "SELECT id FROM team_invite WHERE team_id=$1 ORDER BY id FOR UPDATE NOWAIT",
            team
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(super::lock_error)?;
        before["open_invites"] = json!(open_invites.len());
        before["open_invite_ids"] = json!(open_invites);
    }
    let storage = sqlx::query!(
        "SELECT quota_bytes,used_bytes,reserved_bytes,deficit_bytes,version FROM storage_accounts
         WHERE owner_kind='team' AND owner_id=$1 FOR UPDATE",
        team
    )
    .fetch_optional(&mut *conn)
    .await?;
    let impact = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM team_user WHERE team_id=$1 AND ($2::text IS NULL OR user_id=$2)) AS "seats!",
            (SELECT count(*) FROM team_join_applications WHERE team_id=$1 AND status='pending') AS "applications!",
            (SELECT count(*) FROM bots WHERE team_id=$1 AND deleted_at IS NULL) AS "bots!",
            (SELECT count(*) FROM agent_repos WHERE team_id=$1) AS "agent_repos!",
            (SELECT count(*) FROM comms_channel_participants p JOIN comms_channels c ON c.id=p.channel_id
             WHERE c.team_id=$1 AND p.left_at IS NULL AND ($2 IS NULL OR p.user_id=$2)) AS "channels!",
            (SELECT COALESCE(sum(consented_cap_bytes),0)::bigint FROM team_storage_contributions
             WHERE team_id=$1 AND ($2 IS NULL OR account_id=$3::uuid)) AS "withdrawn!",
            (SELECT COALESCE(sum(allocated_bytes),0)::bigint FROM team_storage_contributions
             WHERE team_id=$1 AND ($2 IS NULL OR account_id=$3)) AS "released!",
            count(*) FILTER (WHERE orphaned) AS "orphans!",
            count(*) FILTER (WHERE orphaned OR $2 IS NULL OR created_by=$2 OR agent_user_id=$2) AS "remaining!"
           FROM owner_team_open_jobs WHERE team_id=$1"#,
        team,user,withdrawal
    ).fetch_one(&mut *conn).await?;
    before["affected_members"] = json!(impact.seats);
    before["withdrawn_cap_bytes"] = json!(impact.withdrawn);
    before["released_allocation_bytes"] = json!(impact.released);
    before["channel_memberships"] = json!(impact.channels);
    before["orphaned_jobs"] = json!(impact.orphans);
    after["orphaned_jobs"] = json!(impact.remaining);
    if leaving.is_none() {
        before["pending_applications"] = json!(impact.applications);
        before["active_bots"] = json!(impact.bots);
        before["agent_repositories"] = json!(impact.agent_repos);
    }
    let Some(storage) = storage else {
        before["drive"] = json!("not_provisioned");
        after["writable"] = json!(false);
        return Ok(());
    };
    let contributors = sqlx::query_as!(
        ContributorCapacityInput,
        "SELECT c.account_id,s.quota_bytes,s.used_bytes,s.reserved_bytes,c.consented_cap_bytes
         FROM team_storage_contributions c JOIN storage_accounts s ON s.owner_kind='account' AND s.owner_id=c.account_id
         WHERE c.team_id=$1 AND $2::bool AND c.account_id IS DISTINCT FROM $3::uuid
         ORDER BY c.account_id FOR UPDATE OF s,c",
        team,leaving.is_some(),withdrawal
    ).fetch_all(conn).await?;
    let plan = compute_team_allocation_plan(
        storage.quota_bytes,
        storage.used_bytes,
        storage.reserved_bytes,
        &contributors,
    );
    let available = team_available_bytes(
        plan.ceiling_bytes,
        storage.used_bytes,
        storage.reserved_bytes,
    );
    before["drive"] = json!({"base_quota_bytes":storage.quota_bytes,"version":storage.version,
        "used_bytes":storage.used_bytes,"reserved_bytes":storage.reserved_bytes,"deficit_bytes":storage.deficit_bytes});
    after["deficit_bytes"] = json!(plan.deficit_bytes);
    after["available_bytes"] = json!(available);
    if leaving.is_some() {
        // The quota engine returns account IDs in ascending order. Hash
        // fixed-width (account, bytes) pairs without exposing personal quotas.
        let mut allocations = Sha256::new();
        for (account, bytes) in plan.allocations {
            allocations.update(account.as_bytes());
            allocations.update(bytes.to_be_bytes());
        }
        after["allocation_sha256"] = json!(format!("{:x}", allocations.finalize()));
    }
    after["writable"] = json!(leaving.is_some() && available > 0);
    Ok(())
}

pub(super) async fn revoke(
    conn: &mut PgConnection,
    team: Uuid,
    leaving: Option<(Uuid, &str, bool)>,
) -> Result<(), ChangeError> {
    if let Some((account, _, withdraw)) = leaving {
        if withdraw && sqlx::query_scalar!(
            "SELECT account_id FROM team_storage_contributions WHERE team_id=$1 AND account_id=$2",
            team,
            account
        )
        .fetch_optional(&mut *conn)
        .await?
        .is_some()
        {
            leave_team_in_tx(conn, account, team)
                .await
                .map_err(quota_error)?;
        }
    } else {
        // All contributors leave at once. Avoid a quadratic rebalance per seat.
        sqlx::query!(
            "DELETE FROM team_storage_contributions WHERE team_id=$1",
            team
        )
        .execute(&mut *conn)
        .await?;
        sqlx::query!(
            "UPDATE storage_accounts SET deficit_bytes=GREATEST(0,used_bytes-quota_bytes+reserved_bytes),
             version=version+1,updated_at=now() WHERE owner_kind='team' AND owner_id=$1",team
        ).execute(&mut *conn).await?;
    }
    let user = leaving.map(|(_, profile, _)| profile);
    sqlx::query!(
        "UPDATE comms_channel_participants p SET left_at=clock_timestamp() FROM comms_channels c
         WHERE p.channel_id=c.id AND c.team_id=$1 AND p.left_at IS NULL AND ($2::text IS NULL OR p.user_id=$2)",
        team,user
    ).execute(&mut *conn).await?;
    // A personal subscription without the team_subscriber marker is not a team grant.
    sqlx::query!(
        r#"DELETE FROM "RolesOnUsers" r USING team_user m
           WHERE m.team_id=$1 AND ($2::text IS NULL OR m.user_id=$2) AND r."userId"=m.user_id
           AND r."roleId" IN ('team_subscriber','sub_opus','sub_business','sub_max')
           AND EXISTS (SELECT 1 FROM "RolesOnUsers" s WHERE s."userId"=m.user_id AND s."roleId"='team_subscriber')"#,
        team,user
    ).execute(&mut *conn).await?;
    let removed = sqlx::query!(
        "DELETE FROM team_user WHERE team_id=$1 AND ($2::text IS NULL OR (user_id=$2 AND team_role<>'owner'))",
        team,
        user
    )
    .execute(conn)
    .await?;
    if leaving.is_some() && removed.rows_affected() != 1 {
        return Err(ChangeError::Conflict);
    }
    Ok(())
}

pub(super) async fn archive(
    conn: &mut PgConnection,
    team: Uuid,
    owner: Uuid,
) -> Result<(), ChangeError> {
    sqlx::query!(
        "UPDATE owner_invitations SET state='cancelled',resolved_at=clock_timestamp()
         WHERE team_id=$1 AND state='pending'",
        team
    )
    .execute(&mut *conn)
    .await?;
    // Bot auth requires both a valid token and a live bot. Retire the bot
    // even if a token issuance passed its access check just before archive.
    sqlx::query!(
        "UPDATE bots SET deleted_at=clock_timestamp(),updated_at=clock_timestamp()
         WHERE team_id=$1 AND deleted_at IS NULL",
        team
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE bot_tokens bt SET revoked_at=clock_timestamp() FROM bots b
         WHERE bt.bot_id=b.id AND b.team_id=$1 AND bt.revoked_at IS NULL",
        team
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        r#"DELETE FROM "UserApiKey" k USING team_agents a WHERE a.team_id=$1 AND k.user_id=a.user_id"#,
        team
    ).execute(&mut *conn).await?;
    sqlx::query!(
        "DELETE FROM agent_repo_clone_tokens t USING agent_repos r
         WHERE t.agent_user_id=r.agent_user_id AND r.team_id=$1",
        team
    )
    .execute(&mut *conn)
    .await?;
    // Preserve repositories and job history. No client receives the new hash.
    sqlx::query!(
        "UPDATE agent_repos SET token_hash=encode(sha256(uuid_send(gen_random_uuid())), 'hex')
         WHERE team_id=$1",
        team
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE team SET archived_at=clock_timestamp(),workspace_version=workspace_version+1,
         seat_count=0,auto_join_domain=NULL,allow_non_admin_invites=false WHERE id=$1",
        team
    )
    .execute(&mut *conn)
    .await?;
    revoke(conn, team, None).await?;
    sqlx::query!("DELETE FROM team_invite WHERE team_id=$1", team)
        .execute(&mut *conn)
        .await?;
    sqlx::query!("DELETE FROM team_invite_link WHERE team_id=$1", team)
        .execute(&mut *conn)
        .await?;
    sqlx::query!(
        "UPDATE team_invite_links_v2 SET revoked_at=now() WHERE team_id=$1 AND revoked_at IS NULL",
        team
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE team_invite_intents SET status='revoked' WHERE team_id=$1 AND status='pending'",
        team
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE team_join_applications SET status='rejected',reviewed_at=clock_timestamp(),reviewed_by=$2
         WHERE team_id=$1 AND status='pending'",team,owner
    ).execute(&mut *conn).await?;
    sqlx::query!(
        "UPDATE comms_channels SET auto_join_team=false,join_code=NULL WHERE team_id=$1",
        team
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!("UPDATE published_channels SET unpublished_at=now() WHERE owner_kind='team' AND owner_id=$1 AND unpublished_at IS NULL",team)
        .execute(&mut *conn).await?;
    sqlx::query!("UPDATE handles SET state='retired',version=version+1,updated_at=now() WHERE team_id=$1 AND state='active'",team)
        .execute(&mut *conn).await?;
    sqlx::query!("UPDATE public_profiles SET visibility='private',version=version+1,updated_at=now() WHERE owner_kind='team' AND owner_id=$1",team)
        .execute(&mut *conn).await?;
    sqlx::query!("UPDATE provisioning_operations SET state='revoked',updated_at=now() WHERE owner_kind='team' AND owner_id=$1 AND state IN ('pending','processing','retryable')",team)
        .execute(conn).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::owner_membership::{
        add_invited_member, execute, prepare, preview, test::person,
    };
    use sqlx::PgPool;

    async fn create_team(conn: &mut PgConnection, owner: Uuid) -> Uuid {
        let result = execute(
            conn,
            owner,
            Uuid::now_v7(),
            &json!({"action":"create_team","account_id":owner,"handle":"studio","name":"Studio"}),
        )
        .await
        .unwrap();
        serde_json::from_value(result["team_id"].clone()).unwrap()
    }

    async fn invite(conn: &mut PgConnection, team: Uuid, inviter: &str, id: Uuid, email: &str) {
        sqlx::query!(
            "INSERT INTO team_invite(id,team_id,invited_by,email) VALUES ($1,$2,$3,$4)",
            id,
            team,
            inviter,
            email,
        )
        .execute(conn)
        .await
        .unwrap();
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn archive_impact_changes_when_open_invite_is_replaced(db: PgPool) {
        let mut tx = db.begin().await.unwrap();
        let (owner, inviter) = person(&mut tx).await;
        let team = create_team(&mut tx, owner).await;
        let kept = Uuid::from_u128(3);
        let original = Uuid::from_u128(1);
        let replacement = Uuid::from_u128(2);
        invite(&mut tx, team, &inviter, kept, "kept@example.org").await;
        invite(&mut tx, team, &inviter, original, "original@example.org").await;

        let command = json!({"action":"archive_team","team_id":team});
        let first = preview(&mut tx, &command).await.unwrap();
        sqlx::query!("DELETE FROM team_invite WHERE id=$1", original)
            .execute(&mut *tx)
            .await
            .unwrap();
        invite(
            &mut tx,
            team,
            &inviter,
            replacement,
            "replacement@example.org",
        )
        .await;

        let next = preview(&mut tx, &command).await.unwrap();
        assert_eq!(first.before["version"], next.before["version"]);
        assert_eq!(first.before["open_invites"], json!(2));
        assert_eq!(next.before["open_invites"], json!(2));
        assert_eq!(first.before["open_invite_ids"], json!([original, kept]));
        assert_eq!(next.before["open_invite_ids"], json!([replacement, kept]));

        let (unchanged, action) = prepare(&mut tx, &command).await.unwrap();
        assert_eq!(next.before, unchanged.before);
        action.apply(&mut tx, owner, Uuid::now_v7()).await.unwrap();
        assert!(
            sqlx::query_scalar!("SELECT id FROM team_invite WHERE team_id=$1", team)
                .fetch_all(&mut *tx)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn departure_impact_changes_when_remaining_storage_charge_moves(db: PgPool) {
        let mut tx = db.begin().await.unwrap();
        let (owner, _) = person(&mut tx).await;
        let (departing, _) = person(&mut tx).await;
        let (other, _) = person(&mut tx).await;
        let team = create_team(&mut tx, owner).await;
        for member in [departing, other] {
            assert!(
                add_invited_member(&mut tx, team, member)
                    .await
                    .unwrap()
                    .is_some()
            );
        }
        sqlx::query!(
            "INSERT INTO storage_accounts(owner_kind,owner_id,quota_bytes,used_bytes)
             VALUES ('account',$1,50,0),('account',$2,50,50),('account',$3,50,0)",
            owner,
            other,
            departing,
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO team_storage_contributions(account_id,team_id,consented_cap_bytes,allocated_bytes)
             VALUES ($1,$4,50,0),($2,$4,50,0),($3,$4,50,50)",
            owner,
            other,
            departing,
            team,
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query!(
            "UPDATE storage_accounts SET used_bytes=quota_bytes+50 WHERE owner_kind='team' AND owner_id=$1",
            team,
        )
        .execute(&mut *tx)
        .await
        .unwrap();

        let command = json!({"action":"remove_member","team_id":team,"account_id":departing});
        let first = preview(&mut tx, &command).await.unwrap();
        sqlx::query!(
            "UPDATE storage_accounts SET used_bytes=50-used_bytes
             WHERE owner_kind='account' AND owner_id IN ($1,$2)",
            owner,
            other,
        )
        .execute(&mut *tx)
        .await
        .unwrap();

        let next = preview(&mut tx, &command).await.unwrap();
        assert_eq!(first.before, next.before);
        assert_eq!(
            first.after["available_bytes"],
            next.after["available_bytes"]
        );
        assert_eq!(first.after["deficit_bytes"], next.after["deficit_bytes"]);
        assert_ne!(
            first.after["allocation_sha256"],
            next.after["allocation_sha256"]
        );

        let (unchanged, action) = prepare(&mut tx, &command).await.unwrap();
        assert_eq!(next.after, unchanged.after);
        action.apply(&mut tx, owner, Uuid::now_v7()).await.unwrap();
        assert_eq!(
            sqlx::query_scalar!(
                "SELECT account_id FROM team_storage_contributions WHERE team_id=$1 AND allocated_bytes=50",
                team
            )
            .fetch_one(&mut *tx)
            .await
            .unwrap(),
            other
        );
    }
}
