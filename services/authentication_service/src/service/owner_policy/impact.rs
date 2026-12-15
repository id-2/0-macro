use super::*;
use engine::{Context, compile, compile_selected};
use sha2::{Digest, Sha256};

#[cfg(test)]
mod test;

pub(super) struct Snapshot {
    pub at: Stamp,
    pub identity: Identity,
}

// One row per linked identity and event boundary. Rights are resolved by the
// directory, never inferred from an email, a request field or a manual payment.
pub(super) async fn snapshots(
    conn: &mut PgConnection,
    dates: &[Stamp],
    account: Option<Uuid>,
) -> Result<Vec<Snapshot>, ChangeError> {
    let rows = sqlx::query!(
        r#"WITH checkpoints AS (
            SELECT a.id, unnest($1::timestamptz[]) AS instant FROM accounts a
            WHERE $2::uuid IS NULL OR a.id=$2
            UNION
            SELECT m.account_id, d.instant FROM owner_plan_assignments m
            CROSS JOIN LATERAL (VALUES (greatest(m.starts_at,m.created_at)),(m.ends_at)) d(instant)
            WHERE $2 IS NULL AND m.revoked_at IS NULL AND d.instant > ($1::timestamptz[])[1]
        )
        SELECT c.instant AS "instant!", a.id AS "id!", a.created_at AS "created_at!", a.status='active' AS "active!",
            l.rox_user_id AS "user_id?", coalesce(l.is_primary,false) AS "is_primary!",
            coalesce(u."isAgent",false) AS "agent!", t.id AS "team_id?",
            e.plan_tier AS "plan!",e.subscribed AS "subscribed!",e.source AS "source!",e.expires_at AS "expires_at?"
        FROM checkpoints c JOIN accounts a ON a.id=c.id
        JOIN LATERAL owner_effective_entitlement(a.id,c.instant) e ON true
        LEFT JOIN LATERAL (
            SELECT l.user_profile_id,l.rox_user_id,l.is_primary FROM account_user_links l
            WHERE l.account_id=a.id AND c.instant >= transaction_timestamp()
            UNION ALL
            SELECT h.user_profile_id,h.rox_user_id,h.is_primary FROM owner_profile_history h
            WHERE h.account_id=a.id AND c.instant < transaction_timestamp()
              AND h.valid_from <= c.instant AND (h.valid_until IS NULL OR c.instant < h.valid_until)
        ) l ON true
        LEFT JOIN "User" u ON u.id=l.user_profile_id AND u.rox_user_id=l.rox_user_id
        LEFT JOIN LATERAL (
            SELECT t.id FROM team_user tu JOIN team t ON t.id=tu.team_id
            WHERE tu.user_id=l.user_profile_id AND t.archived_at IS NULL AND c.instant >= transaction_timestamp()
            UNION ALL
            SELECT h.team_id FROM owner_team_membership_history h
            WHERE h.account_id=a.id AND c.instant < transaction_timestamp()
              AND h.valid_from <= c.instant AND (h.valid_until IS NULL OR c.instant < h.valid_until)
        ) t ON true
        ORDER BY a.id,c.instant,l.is_primary DESC,l.rox_user_id,t.id"#,
        dates, account
    ).fetch_all(conn).await?;
    Ok(rows
        .into_iter()
        .map(|row| Snapshot {
            at: row.instant,
            identity: Identity {
                account_id: row.id,
                user_id: row.user_id,
                team_id: row.team_id,
                primary: row.is_primary,
                active: row.active,
                agent: row.agent,
                created_at: row.created_at,
                plan: row.plan,
                subscribed: row.subscribed,
                source: row.source,
                expires_at: row.expires_at,
            },
        })
        .collect())
}

#[derive(Default)]
pub(super) struct Impact {
    pub targets: BTreeSet<(Uuid, Channel)>,
    pub conflicts: Vec<Value>,
    pub fingerprint: String,
}

impl Impact {
    pub fn accounts(&self) -> usize {
        let mut last = None;
        self.targets
            .iter()
            .filter(|(id, _)| last.replace(*id) != Some(*id))
            .count()
    }

    // Only immutable IDs and enum values enter the audit trail. Rule names
    // and model aliases belong exclusively to the authenticated details view.
    pub fn audit_examples(&self) -> Vec<Value> {
        self.conflicts
            .iter()
            .map(|example| {
                let mut audit = json!({
                    "account_id":example["account_id"],"channel":example["channel"],
                    "field":example["conflict"]["field"]
                });
                if let Some(tier) = example.get("plan_tier") {
                    audit["plan_tier"] = tier.clone();
                }
                audit
            })
            .collect()
    }

    fn check_tier_profiles(&mut self, policy: &Policy, dates: &[Stamp]) {
        let tier_rule = |r: &Rule| matches!(r.level, Level::Base | Level::Plan | Level::Type);
        if self.conflicts.len() == 10 || !policy.rules.iter().any(tier_rule) {
            return;
        }

        // A new identity must not match an account, user, key or membership
        // exception. Its generic contexts must also avoid named limit IDs.
        let mut reserved: BTreeSet<_> = policy.memberships.iter().map(|m| m.account_id).collect();
        let mut bindings = BTreeSet::new();
        for r in &policy.rules {
            reserved.extend(r.account_id);
            if matches!(r.level, Level::Account | Level::User)
                && let Ok(id) = Uuid::parse_str(&r.subject)
            {
                reserved.insert(id);
            }
            for limit in &r.limits {
                if let Some(id) = limit.id {
                    reserved.insert(id);
                    if tier_rule(r) {
                        bindings.insert((limit.scope, id));
                    }
                }
            }
        }
        let generic = (1..)
            .map(Uuid::from_u128)
            .find(|id| !reserved.contains(id))
            .expect("a finite policy cannot exhaust UUIDs");
        let mut who = Identity {
            account_id: generic,
            user_id: Some(generic),
            team_id: None,
            primary: true,
            agent: false,
            active: true,
            created_at: dates[0],
            plan: String::new(),
            subscribed: false,
            source: String::new(),
            expires_at: None,
        };

        // These are the tiers and subscription states produced by
        // owner_effective_entitlement, without an account-specific expiry.
        for (tier, subscribed) in [
            ("rox_pilot", false),
            ("premium", true),
            ("business", true),
            ("max", true),
        ] {
            who.plan.clear();
            who.plan.push_str(tier);
            who.subscribed = subscribed;
            for agent in [false, true] {
                who.agent = agent;
                for &at in dates {
                    for model in &policy.models {
                        for channel in [Channel::Internal, Channel::External] {
                            if !model.routes.iter().any(|r| r.channel == channel) {
                                continue;
                            }
                            let internal = channel == Channel::Internal;
                            let ctx = Context {
                                channel,
                                key_id: None,
                                team_id: internal.then_some(generic),
                                workspace_id: internal.then_some(generic),
                            };
                            // Limits compete only within a field, so named
                            // bindings need no Cartesian product of contexts.
                            let conflict =
                                compile(policy, &who, model, ctx, at).err().or_else(|| {
                                    bindings.iter().find_map(|&(scope, id)| {
                                        let mut selected = ctx;
                                        match scope {
                                            Scope::Key => selected.key_id = Some(id),
                                            Scope::Profile if internal => who.user_id = Some(id),
                                            Scope::Team | Scope::Workspace if internal => {
                                                selected.team_id = Some(id);
                                                selected.workspace_id = Some(id);
                                            }
                                            _ => return None,
                                        }
                                        let result = compile_selected(
                                            policy,
                                            &who,
                                            model,
                                            selected,
                                            at,
                                            false,
                                            |f| f.scope == scope,
                                        );
                                        who.user_id = Some(generic);
                                        result.err()
                                    })
                                });
                            if let Some(conflict) = conflict {
                                self.conflicts.push(json!({
                                    "account_id": null, "plan_tier": tier, "channel": channel,
                                    "model": model.id, "conflict": conflict
                                }));
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    fn compare(&mut self, pair: [&Policy; 2], identity: &Identity, ctx: Context, at: Stamp) {
        let [before, after] = pair;
        let channel = ctx.channel;
        let target = (identity.account_id, channel);
        let exposed = |m: &Model| m.routes.iter().any(|r| r.channel == channel);
        if before.time_zone != after.time_zone
            || before.models.iter().any(|m| {
                exposed(m)
                    && !after
                        .models
                        .iter()
                        .any(|new| m.id == new.id && exposed(new))
            })
        {
            self.targets.insert(target);
        }
        for model in &after.models {
            if !exposed(model) {
                continue;
            }
            let next = match compile(after, identity, model, ctx, at) {
                Ok(next) => next,
                Err(conflict) => {
                    if self.conflicts.len() < 10 {
                        let example = json!({"account_id":identity.account_id,"channel":channel,
                            "model":model.id,"conflict":conflict});
                        if !self.conflicts.contains(&example) {
                            self.conflicts.push(example);
                        }
                    }
                    self.targets.insert(target);
                    continue;
                }
            };
            if self.targets.contains(&target) {
                continue;
            }
            let unchanged = before
                .models
                .iter()
                .find(|m| m.id == model.id)
                .is_some_and(|old| {
                    let selected = |r: &&Route| r.channel == channel;
                    old.routes
                        .iter()
                        .filter(selected)
                        .eq(model.routes.iter().filter(selected))
                        && compile(before, identity, old, ctx, at)
                            .is_ok_and(|previous| previous == next)
                });
            if !unchanged {
                self.targets.insert(target);
            }
        }
    }
}

pub(super) async fn analyze(
    conn: &mut PgConnection,
    before: &Policy,
    after: &Policy,
    now: Stamp,
) -> Result<Impact, ChangeError> {
    let mut dates = BTreeSet::from([now]);
    let mut keys = BTreeSet::from([None]);
    let mut account_keys = BTreeMap::<Uuid, BTreeSet<Option<Uuid>>>::new();
    let mut impact = Impact::default();
    for p in [before, after] {
        for r in &p.rules {
            dates.extend(
                [r.starts_at, r.ends_at]
                    .into_iter()
                    .flatten()
                    .filter(|&t| t > now),
            );
            if let Some(account) = r.account_id {
                account_keys.entry(account).or_default().insert(Some(
                    Uuid::parse_str(&r.subject).map_err(|_| ChangeError::Invalid)?,
                ));
            } else {
                keys.extend(
                    r.limits
                        .iter()
                        .filter(|l| l.scope == Scope::Key)
                        .map(|l| l.id),
                );
            }
        }
        for m in &p.memberships {
            dates.extend(
                [m.starts_at, m.ends_at]
                    .into_iter()
                    .flatten()
                    .filter(|&t| t > now),
            );
        }
    }
    let dates: Vec<_> = dates.into_iter().collect();
    let people = snapshots(conn, &dates, None).await?;
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(&[before, after]).map_err(|_| ChangeError::Invalid)?);
    // Hash fixed event times, not the wall clock. Crossing a boundary, losing
    // membership or changing a right invalidates the signed impact preview.
    for Snapshot { at, identity } in &people {
        hash.update(
            serde_json::to_vec(&((*at != now).then_some(at), identity))
                .map_err(|_| ChangeError::Invalid)?,
        );
        let personal_keys = account_keys.get(&identity.account_id).into_iter().flatten();
        for &key_id in keys.iter().chain(personal_keys) {
            for channel in [Channel::Internal, Channel::External] {
                let ctx = Context {
                    channel,
                    key_id,
                    team_id: None,
                    workspace_id: None,
                };
                impact.compare([before, after], identity, ctx, *at);
                if channel == Channel::Internal && identity.team_id.is_some() {
                    let team = Context {
                        team_id: identity.team_id,
                        ..ctx
                    };
                    impact.compare([before, after], identity, team, *at);
                    impact.compare(
                        [before, after],
                        identity,
                        Context {
                            workspace_id: identity.team_id,
                            ..team
                        },
                        *at,
                    );
                }
            }
        }
    }
    impact.check_tier_profiles(after, &dates);
    hash.update(serde_json::to_vec(&impact.targets).map_err(|_| ChangeError::Invalid)?);
    impact.fingerprint = format!("{:x}", hash.finalize());
    Ok(impact)
}
