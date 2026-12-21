use super::*;
use chrono::Duration;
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
    limit: Option<i64>,
) -> Result<Vec<Snapshot>, ChangeError> {
    let rows = sqlx::query!(
        r#"WITH checkpoints AS (
            SELECT a.id, unnest($1::timestamptz[]) AS instant
            FROM (
                SELECT id FROM accounts WHERE $2::uuid IS NULL OR id=$2
                LIMIT (($3::bigint-1)/nullif(cardinality($1::timestamptz[]),0)+1)
            ) a
            UNION
            SELECT m.account_id, d.instant FROM owner_plan_assignments m
            CROSS JOIN LATERAL (VALUES (greatest(m.starts_at,m.created_at)),(m.ends_at)) d(instant)
            WHERE $2 IS NULL AND m.revoked_at IS NULL AND d.instant > ($1::timestamptz[])[1]
        )
        SELECT * FROM (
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
            WHERE h.account_id=a.id AND h.user_profile_id=l.user_profile_id
              AND c.instant < transaction_timestamp()
              AND h.valid_from <= c.instant AND (h.valid_until IS NULL OR c.instant < h.valid_until)
        ) t ON true
        LIMIT $3
        ) bounded
        ORDER BY "id!","instant!","is_primary!" DESC,"user_id?","team_id?""#,
        dates, account, limit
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

const MAX_IMPACT_WORK: usize = 4_000_000;
const MAX_SNAPSHOTS: usize = 32_768;
const MAX_IMPACT_EDITIONS: i64 = 256;
// A calendar month can have 31 days plus offset changes. Keep the edition
// immediately preceding this horizon as a possible pin.
const PIN_LOOKBACK_DAYS: i64 = 35;

fn exposed(model: &Model, channel: Channel) -> bool {
    model.routes.iter().any(|r| r.channel == channel)
}

#[derive(Clone, Copy)]
struct Cutover {
    old: usize,
    at: Stamp,
}

const PIN_PERIODS: [Period; 4] = [Period::Day, Period::Minute, Period::Week, Period::Month];

struct Rollout<'a> {
    before: &'a Policy,
    history: Vec<Edition>,
    cutovers: Vec<[Cutover; PIN_PERIODS.len()]>,
    legacy: Option<LegacyCutovers>,
    now: Stamp,
}

struct LegacyCutovers {
    first_day: Stamp,
    ends: Vec<[Stamp; PIN_PERIODS.len()]>,
}

impl<'a> Rollout<'a> {
    async fn load(
        conn: &mut PgConnection,
        version: i64,
        before: &'a Policy,
        after: &Policy,
        now: Stamp,
    ) -> Result<Self, ChangeError> {
        // These aliases/channels can see quota rules that have never been
        // compiled for them in an older edition.
        let adds_exposure = after.models.iter().any(|model| {
            [Channel::Internal, Channel::External]
                .into_iter()
                .any(|channel| {
                    exposed(model, channel) && !Self::was_exposed(before, model, channel)
                })
        });
        let cutoff = now - Duration::days(PIN_LOOKBACK_DAYS);
        let history = if adds_exposure {
            let rows = sqlx::query_as::<_, (i64, Stamp, Value)>(
                "WITH tail AS MATERIALIZED (
                    SELECT version,published_at FROM owner_policy_versions
                    WHERE version <= $1 ORDER BY version DESC LIMIT $3
                )
                SELECT t.version,t.published_at,v.policy
                FROM tail t JOIN owner_policy_versions v USING(version)
                WHERE t.published_at >= $2
                   OR t.version = (SELECT max(version) FROM tail WHERE published_at < $2)
                ORDER BY t.version",
            )
            .bind(version)
            .bind(cutoff)
            .bind(MAX_IMPACT_EDITIONS + 1)
            .fetch_all(conn)
            .await?;
            if rows.len() > MAX_IMPACT_EDITIONS as usize
                || rows
                    .first()
                    .is_some_and(|(version, at, _)| *version > 1 && *at >= cutoff)
            {
                return Err(ChangeError::Invalid);
            }
            rows.into_iter()
                .map(|(version, at, policy)| {
                    Ok(Edition {
                        version,
                        at,
                        policy: parse_policy(&policy)?,
                    })
                })
                .collect::<Result<Vec<_>, ChangeError>>()?
        } else {
            Vec::new()
        };
        let end = |index: usize, period| {
            let successor = history.get(index + 1).map_or(now, |v| v.at);
            windows::next_boundary(
                period,
                successor - Duration::nanoseconds(1),
                history[index].policy.time_zone,
            )
        };
        let cutovers = history
            .iter()
            .map(|edition| {
                PIN_PERIODS.map(|period| {
                    let (old, _) = windows::selected(&history, edition.at, period, now);
                    Cutover {
                        old,
                        at: end(old, period),
                    }
                })
            })
            .collect();
        // An identity older than the anchor can inherit earlier zone
        // transitions. Test each possible surviving pin for that identity
        // rather than guessing which one its omitted history selected.
        let legacy = history.first().filter(|v| v.version > 1).map(|_| {
            let ends: Vec<_> = (0..history.len())
                .map(|index| PIN_PERIODS.map(|period| end(index, period)))
                .collect();
            let first_day = ends
                .iter()
                .map(|ends| ends[0])
                .filter(|&day| day >= now)
                .min()
                .unwrap_or(now);
            LegacyCutovers { first_day, ends }
        });
        Ok(Self {
            before,
            history,
            cutovers,
            legacy,
            now,
        })
    }

    fn was_exposed(policy: &Policy, model: &Model, channel: Channel) -> bool {
        policy
            .models
            .iter()
            .any(|old| old.id == model.id && exposed(old, channel))
    }

    fn conflict(
        &self,
        who: &Identity,
        model: &Model,
        ctx: Context,
        at: Stamp,
        scope: Option<Scope>,
        created_at: Stamp,
    ) -> Option<(i64, Value)> {
        if self.history.is_empty()
            || created_at > self.now
            || Self::was_exposed(self.before, model, ctx.channel)
        {
            return None;
        }
        let legacy = self
            .legacy
            .as_ref()
            .filter(|_| created_at < self.history[0].at);
        let initial = windows::edition_at(&self.history, created_at);
        let [day, minute, week, month] = self.cutovers[initial];
        if at < legacy.map_or(day.at, |legacy| legacy.first_day) {
            return None;
        }
        // Access has switched to the new day's catalog. Minute, week and
        // month may still be pinned. Concurrent follows the day cutover.
        let calendar = [
            (Period::Minute, minute),
            (Period::Week, week),
            (Period::Month, month),
        ]
        .map(|(period, cutover)| (period, (at < cutover.at).then_some(cutover.old)));
        // An open package carries its captured version, not the version
        // inferred from its timestamp. It can survive the cutover for 5h.
        let package = at < self.now + Duration::hours(5);
        let first = if package || legacy.is_some() {
            0
        } else {
            calendar.iter().filter_map(|&(_, index)| index).min()?
        };
        self.history
            .iter()
            .enumerate()
            .skip(first)
            .find_map(|(index, edition)| {
                let is_pinned = |period| match legacy {
                    Some(legacy) => PIN_PERIODS
                        .iter()
                        .position(|&p| p == period && p != Period::Day)
                        .is_some_and(|slot| at < legacy.ends[index][slot]),
                    None => calendar.contains(&(period, Some(index))),
                };
                if !package && !PIN_PERIODS[1..].iter().copied().any(is_pinned) {
                    return None;
                }
                let model = edition
                    .policy
                    .models
                    .iter()
                    .find(|m| m.id == model.id)
                    .unwrap_or(model);
                compile_selected(&edition.policy, who, model, ctx, at, false, |field| {
                    scope.is_none_or(|scope| field.scope == scope)
                        && if field.period == Period::Package {
                            package
                        } else {
                            is_pinned(field.period)
                        }
                })
                .err()
                .map(|conflict| (edition.version, conflict))
            })
    }
}

fn tier_rule(r: &Rule) -> bool {
    matches!(r.level, Level::Base | Level::Plan | Level::Type)
}

fn policy_work(policy: &Policy) -> usize {
    let membership_checks = policy
        .rules
        .iter()
        .filter(|r| matches!(r.level, Level::Group | Level::Category))
        .count()
        .saturating_mul(policy.memberships.len());
    let fields = policy.rules.iter().map(|r| r.limits.len()).sum::<usize>();
    let routes = policy.models.iter().map(|m| m.routes.len()).sum::<usize>();
    1_usize
        .saturating_add(policy.rules.len())
        .saturating_add(policy.models.len())
        .saturating_add(fields)
        .saturating_add(routes)
        .saturating_add(membership_checks)
}

async fn snapshot_budget(
    conn: &mut PgConnection,
    now: Stamp,
    dates: usize,
    per_snapshot: usize,
    tier_work: usize,
) -> Result<usize, ChangeError> {
    let available = MAX_IMPACT_WORK
        .checked_sub(tier_work)
        .ok_or(ChangeError::Invalid)?;
    let max_rows = MAX_SNAPSHOTS.min(available / per_snapshot);
    // Reject before joining dates to accounts or resolving any identities.
    // Count at most one row past the budget; each surviving assignment can
    // contribute at most two additional checkpoints.
    let (accounts, assignments) = sqlx::query_as::<_, (i64, i64)>(
        "SELECT
            (SELECT count(*) FROM (SELECT 1 FROM accounts LIMIT $2) accounts),
            (SELECT count(*) FROM (SELECT 1 FROM owner_plan_assignments
             WHERE revoked_at IS NULL AND ends_at > $1 LIMIT $2) assignments)",
    )
    .bind(now)
    .bind(max_rows as i64 + 1)
    .fetch_one(conn)
    .await?;
    let checkpoints = (accounts as usize)
        .saturating_mul(dates)
        .saturating_add((assignments as usize).saturating_mul(2));
    if checkpoints > max_rows {
        return Err(ChangeError::Invalid);
    }
    Ok(max_rows)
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

    fn check_tier_profiles(
        &mut self,
        policy: &Policy,
        dates: &[Stamp],
        rollout: Option<&Rollout<'_>>,
    ) {
        let policies = || {
            std::iter::once(policy).chain(
                rollout
                    .into_iter()
                    .flat_map(|rollout| rollout.history.iter().map(|v| &v.policy)),
            )
        };
        if self.conflicts.len() == 10
            || policy.models.is_empty()
            || !policies().any(|p| p.rules.iter().any(tier_rule))
        {
            return;
        }

        // A new identity must not match an account, user, key or membership
        // exception. Its generic contexts must also avoid named limit IDs.
        let mut reserved: BTreeSet<_> = policies()
            .flat_map(|p| &p.memberships)
            .map(|m| m.account_id)
            .collect();
        let mut bindings = BTreeSet::new();
        for r in policies().flat_map(|p| &p.rules) {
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

        let conflict =
            |who: &Identity, model: &Model, ctx: Context, at: Stamp, scope: Option<Scope>| {
                compile_selected(policy, who, model, ctx, at, scope.is_none(), |f| {
                    scope.is_none_or(|scope| scope == f.scope)
                })
                .err()
                .map(|conflict| (None, conflict))
                .or_else(|| {
                    let rollout = rollout?;
                    rollout
                        .legacy
                        .as_ref()
                        .map(|_| rollout.history[0].at - Duration::microseconds(1))
                        .into_iter()
                        .chain(rollout.history.iter().map(|edition| edition.at))
                        .find_map(|created_at| {
                            rollout
                                .conflict(who, model, ctx, at, scope, created_at)
                                .map(|(version, conflict)| (Some(version), conflict))
                        })
                })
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
                            let failure = conflict(&who, model, ctx, at, None).or_else(|| {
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
                                    let result = conflict(&who, model, selected, at, Some(scope));
                                    who.user_id = Some(generic);
                                    result
                                })
                            });
                            if let Some((version, conflict)) = failure {
                                let mut example = json!({
                                    "account_id": null, "plan_tier": tier, "channel": channel,
                                    "model": model.id, "conflict": conflict
                                });
                                if let Some(version) = version {
                                    example["policy_version"] = json!(version);
                                }
                                self.conflicts.push(example);
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    fn record_conflict(
        &mut self,
        target: (Uuid, Channel),
        model: &Model,
        version: Option<i64>,
        conflict: Value,
    ) {
        if self.conflicts.len() < 10 {
            let mut example = json!({"account_id":target.0,"channel":target.1,
                "model":model.id,"conflict":conflict});
            if let Some(version) = version {
                example["policy_version"] = json!(version);
            }
            if !self.conflicts.contains(&example) {
                self.conflicts.push(example);
            }
        }
        self.targets.insert(target);
    }

    fn compare(
        &mut self,
        rollout: &Rollout<'_>,
        after: &Policy,
        identity: &Identity,
        ctx: Context,
        at: Stamp,
    ) {
        let before = rollout.before;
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
                    self.record_conflict(target, model, None, conflict);
                    continue;
                }
            };
            if self.conflicts.len() < 10
                && let Some((version, conflict)) =
                    rollout.conflict(identity, model, ctx, at, None, identity.created_at)
            {
                self.record_conflict(target, model, Some(version), conflict);
            }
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
    version: i64,
    before: &Policy,
    after: &Policy,
    now: Stamp,
) -> Result<Impact, ChangeError> {
    let mut dates = BTreeSet::from([now]);
    let mut keys = BTreeSet::from([None]);
    let mut account_keys = BTreeMap::<Uuid, BTreeSet<Option<Uuid>>>::new();
    let mut impact = Impact::default();
    let rollout = Rollout::load(conn, version, before, after, now).await?;
    dates.extend(rollout.cutovers.iter().map(|cutovers| cutovers[0].at));
    dates.extend(rollout.legacy.iter().map(|legacy| legacy.first_day));
    let candidate_policies =
        || std::iter::once(after).chain(rollout.history.iter().map(|v| &v.policy));
    let policies = || std::iter::once(before).chain(candidate_policies());
    for p in policies() {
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
    let work = policies()
        .map(policy_work)
        .fold(0_usize, usize::saturating_add)
        .saturating_mul(after.models.len().max(1));
    let contexts = keys
        .len()
        .saturating_add(account_keys.values().map(BTreeSet::len).max().unwrap_or(0));
    // Personal and collaborative contexts: external, internal, team, workspace.
    let per_snapshot = work.saturating_mul(contexts).saturating_mul(4);
    let tier_work = if !after.models.is_empty()
        && candidate_policies().any(|p| p.rules.iter().any(tier_rule))
    {
        let named_bindings = candidate_policies()
            .flat_map(|p| &p.rules)
            .filter(|r| tier_rule(r))
            .flat_map(|r| &r.limits)
            .filter(|l| l.id.is_some())
            .count();
        let profile_ages = rollout.history.len() + usize::from(rollout.legacy.is_some());
        work.saturating_mul(dates.len())
            .saturating_mul(16) // four tiers, two actor types, two channels
            .saturating_mul(named_bindings.saturating_add(1))
            .saturating_mul(profile_ages.max(1))
    } else {
        0
    };
    let max_rows = snapshot_budget(conn, now, dates.len(), per_snapshot, tier_work).await?;
    let dates: Vec<_> = dates.into_iter().collect();
    let people = snapshots(conn, &dates, None, Some(max_rows as i64 + 1)).await?;
    if people.len() > max_rows {
        return Err(ChangeError::Invalid);
    }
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
                impact.compare(&rollout, after, identity, ctx, *at);
                if channel == Channel::Internal && identity.team_id.is_some() {
                    let team = Context {
                        team_id: identity.team_id,
                        ..ctx
                    };
                    impact.compare(&rollout, after, identity, team, *at);
                    impact.compare(
                        &rollout,
                        after,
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
    impact.check_tier_profiles(after, &dates, Some(&rollout));
    hash.update(serde_json::to_vec(&impact.targets).map_err(|_| ChangeError::Invalid)?);
    impact.fingerprint = format!("{:x}", hash.finalize());
    Ok(impact)
}
