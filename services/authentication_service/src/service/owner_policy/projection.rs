use super::*;
use chrono::Duration;
use engine::{Choice, Context, compile_selected};

fn route<'a>(
    model: &'a Model,
    req: &Simulation,
    access: Access,
) -> Result<&'a Route, &'static str> {
    let mut failure = (0, "route_forbidden");
    let mut best: Option<&'a Route> = None;
    for r in &model.routes {
        if r.channel != req.channel
            || req.provider.as_ref().is_some_and(|v| v != &r.provider)
            || req
                .actual_model
                .as_ref()
                .is_some_and(|v| v != &r.actual_model)
            || req.route.as_ref().is_some_and(|v| v != &r.path)
        {
            continue;
        }
        let reason = match (r.status, r.price_micro_usd) {
            (Status::Error, _) => (1, "technical_error"),
            (Status::Unavailable, _) => (2, "provider_unavailable"),
            (Status::Available, None) => (3, "price_unknown"),
            (Status::Available, Some(n)) if n > 0 && access == Access::Free => {
                (4, "route_forbidden")
            }
            _ => {
                let rank =
                    |r: &'a Route| (r.price_micro_usd, &r.provider, &r.actual_model, &r.path);
                if best.is_none_or(|current| rank(r) < rank(current)) {
                    best = Some(r);
                }
                continue;
            }
        };
        failure = failure.max(reason);
    }
    best.ok_or(failure.1)
}

fn denied(reason: &str) -> Value {
    json!({"reason":reason,"allowed":false,"settings":{
        "access":"deny","allowedModels":[],"allowedRoutes":[],"allowedProviders":[],
        "limits":[],"timeZone":"UTC"
    }})
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Opening {
    start: Stamp,
    index: usize,
}

#[derive(Clone, Copy)]
enum Package {
    Unknown,
    Unopened,
    Open(Opening),
}

fn package_openings(
    history: &[Edition],
    req: &Simulation,
    created_at: Stamp,
) -> Result<BTreeMap<Scope, Option<Opening>>, ChangeError> {
    let mut openings = BTreeMap::new();
    for usage in req.usage.iter().filter(|u| u.period == Period::Package) {
        let opening = if let Some((start, version)) = usage.opened_at.zip(usage.policy_version) {
            let index = history
                .binary_search_by_key(&version, |edition| edition.version)
                .map_err(|_| ChangeError::Invalid)?;
            // The opening reader can still have observed an older edition
            // after the next publication acquired its timestamp.
            if start < created_at || start < history[index].at {
                return Err(ChangeError::Invalid);
            }
            Some(Opening { start, index })
        } else {
            None
        };
        if openings
            .insert(usage.scope, opening)
            .is_some_and(|previous| previous != opening)
        {
            return Err(ChangeError::Invalid);
        }
    }
    Ok(openings)
}

struct Window {
    first: usize,
    last: usize,
    partial: bool,
}

impl Window {
    fn contains(&self, index: usize) -> bool {
        (self.first..=self.last).contains(&index)
    }
}

struct LimitChoice<'a> {
    field: Field,
    choice: Choice<'a, Setting>,
    edition: &'a Edition,
    uncertain: bool,
    partial: bool,
}

struct Projection<'a> {
    access: Option<Choice<'a, Access>>,
    limits: Vec<LimitChoice<'a>>,
}

fn project<'a>(
    history: &'a [Edition],
    current: usize,
    model: &Model,
    who: &Identity,
    ctx: Context,
    now: Stamp,
    package: impl Fn(Scope) -> Package,
) -> Result<Projection<'a>, Value> {
    let mut selected = BTreeMap::new();
    let mut indices = BTreeSet::from([current]);
    for edition in history {
        for limit in edition.policy.rules.iter().flat_map(|r| &r.limits) {
            selected
                .entry((limit.scope, limit.period))
                .or_insert_with(|| {
                    let (first, last, partial) = if limit.period == Period::Package {
                        let latest = history.len() - 1;
                        match package(limit.scope) {
                            Package::Unknown => {
                                // Without a snapshot, an accepted request may have
                                // opened the package under any surviving edition.
                                let earliest = who.created_at.max(now - Duration::hours(5));
                                (windows::edition_at(history, earliest), latest, false)
                            }
                            Package::Unopened => (latest, latest, false),
                            Package::Open(opening) => (opening.index, opening.index, false),
                        }
                    } else {
                        let (index, partial) =
                            windows::selected(history, who.created_at, limit.period, now);
                        (index, index, partial)
                    };
                    indices.extend(first..=last);
                    Window {
                        first,
                        last,
                        partial,
                    }
                });
        }
    }

    let mut access = None;
    let mut limits = Vec::new();
    for index in indices {
        let edition = &history[index];
        // Access comes only from the day-effective catalog. Old windows
        // still apply to this request, even if they did not list its model.
        let model = edition
            .policy
            .models
            .iter()
            .find(|m| m.id == model.id)
            .unwrap_or(model);
        let compiled = compile_selected(
            &edition.policy,
            who,
            model,
            ctx,
            now,
            index == current,
            |field| selected[&(field.scope, field.period)].contains(index),
        )?;
        if index == current {
            access = compiled.access;
        }
        limits.extend(compiled.limits.into_iter().map(|(field, choice)| {
            let window = &selected[&(field.scope, field.period)];
            LimitChoice {
                field,
                choice,
                edition,
                uncertain: window.first != window.last,
                partial: window.partial,
            }
        }));
    }
    limits.sort_unstable_by_key(|bound| (bound.field, bound.edition.version));
    Ok(Projection { access, limits })
}

fn effective_access(
    access: Option<&Choice<'_, Access>>,
    who: &Identity,
    now: Stamp,
) -> (Access, Option<&'static str>) {
    match access.map_or(Access::Deny, |a| a.value) {
        _ if !who.active || now < who.created_at => (Access::Deny, Some("account_inactive")),
        Access::Deny => (Access::Deny, Some("policy_denied")),
        Access::Paid | Access::Included if !who.subscribed_at(now) => {
            (Access::Deny, Some("entitlement_expired"))
        }
        mode => (mode, None),
    }
}

fn account_plan_rights(access_version: Option<i64>, rights: Vec<Value>) -> Value {
    json!({
        "scope": "account_plan",
        "key_specific_rights_evaluated": false,
        "access_version": access_version,
        "rights": rights,
    })
}

// Entitlement comparisons show policy rights, not provider availability or
// permission to spend. No particular key is bound, so key-specific exceptions
// cannot be evaluated; no caller-supplied route, key, or usage enters here.
pub(super) fn rights(
    history: &[Edition],
    people: &[&Identity],
    at: Stamp,
    plan: Option<&str>,
) -> Value {
    rights_for_channel(history, people, at, plan, None)
}

pub(super) fn rights_for_channel(
    history: &[Edition],
    people: &[&Identity],
    at: Stamp,
    plan: Option<&str>,
    only_channel: Option<Channel>,
) -> Value {
    let history = &history[..history.partition_point(|v| v.at <= at)];
    let (Some(first), false) = (people.first(), history.is_empty()) else {
        return account_plan_rights(None, Vec::new());
    };
    let (current, _) = windows::selected(history, first.created_at, Period::Day, at);
    let edition = &history[current];
    let mut rights = BTreeMap::new();
    for &person in people {
        let override_plan = plan.map(|tier| {
            let mut identity = person.clone();
            identity.plan = tier.to_owned();
            identity.subscribed = matches!(tier, "premium" | "business" | "max");
            identity.expires_at = None;
            identity
        });
        let who = override_plan.as_ref().unwrap_or(person);
        for (channel, team_id, workspace_id) in [
            (Channel::Internal, None, None),
            (Channel::Internal, who.team_id, None),
            (Channel::Internal, who.team_id, who.team_id),
            (Channel::External, None, None),
        ] {
            if only_channel.is_some_and(|only| only != channel) {
                continue;
            }
            let ctx = Context {
                channel,
                key_id: None,
                team_id,
                workspace_id,
            };
            for model in edition
                .policy
                .models
                .iter()
                .filter(|m| m.routes.iter().any(|r| r.channel == channel))
            {
                rights.entry((who.user_id, team_id, workspace_id, channel, &model.id)).or_insert_with(|| {
                    let mut limits = Vec::new();
                    let (access, reason) = match project(
                        history, current, model, who, ctx, at, |_| Package::Unknown,
                    ) {
                        Ok(projected) => {
                            let (mut access, mut reason) = effective_access(projected.access.as_ref(), who, at);
                            for bound in projected.limits {
                                if !bound.uncertain && bound.choice.value == Setting::Mode(Mode::Deny) {
                                    if matches!(reason, None | Some("quota_exceeded")) {
                                        reason = Some("policy_denied");
                                    }
                                    access = Access::Deny;
                                } else if reason.is_none() && !bound.uncertain
                                    && bound.field.metric == Metric::Requests && bound.choice.value == Setting::Number(0)
                                {
                                    access = Access::Deny;
                                    reason = Some("quota_exceeded");
                                }
                                limits.push(json!({
                                    "scope":bound.field.scope,"period":bound.field.period,
                                    "metric":bound.field.metric,"version":bound.edition.version,
                                    "time_zone":bound.edition.policy.time_zone,
                                    "window_known":!bound.uncertain,"partial_calendar":bound.partial,
                                    "value":bound.choice.value,"rule_id":bound.choice.rule_id
                                }));
                            }
                            if access == Access::Free && !model.routes.iter().any(|r| {
                                r.channel == channel && r.price_micro_usd == Some(0)
                            }) {
                                access = Access::Deny;
                                reason = Some(if model.routes.iter().any(|r| {
                                    r.channel == channel && r.price_micro_usd.is_none()
                                }) { "price_unknown" } else { "route_forbidden" });
                            }
                            (access, reason)
                        }
                        Err(_) if !who.active || at < who.created_at => (Access::Deny, Some("account_inactive")),
                        Err(_) => (Access::Deny, Some("conflict")),
                    };
                    json!({
                        "user_id":who.user_id,"team_id":team_id,"workspace_id":workspace_id,
                        "channel":channel,"model":model.id,"access":access,"reason":reason,"limits":limits
                    })
                });
            }
        }
    }
    account_plan_rights(Some(edition.version), rights.into_values().collect())
}

fn subject(field: Field, who: &Identity, req: &Simulation, route: Option<&Route>) -> Value {
    match field.scope {
        // Core's account is issuer-mapped. '*' matches the bound account, not
        // an arbitrary account ID submitted by a caller.
        Scope::Account => json!("*"),
        Scope::Channel => json!(req.channel),
        Scope::Profile => json!(who.user_id),
        Scope::Key => req.key_id.map_or_else(|| json!("*"), |id| json!(id)),
        Scope::Team => json!(req.team_id),
        Scope::Workspace => json!(req.workspace_id),
        Scope::Model => json!(route.map_or(req.model.as_str(), |r| r.actual_model.as_str())),
    }
}

fn detail(
    bound: &LimitChoice<'_>,
    req: &Simulation,
    now: Stamp,
    requested: Option<u64>,
    state: Option<Package>,
) -> (Value, Option<u64>, Option<&'static str>) {
    let LimitChoice {
        field,
        choice,
        edition,
        partial,
        ..
    } = bound;
    let usage = req.usage.iter().find(|u| u.field() == *field);
    let reset = match field.period {
        Period::Concurrent => None,
        Period::Package => match state {
            Some(Package::Open(opening)) => Some(opening.start + Duration::hours(5)),
            _ => None,
        },
        period => Some(windows::next_boundary(
            period,
            now,
            edition.policy.time_zone,
        )),
    };
    let counters = match state {
        Some(Package::Unopened) => Some((0, 0)),
        Some(Package::Unknown) => None,
        _ if *partial => None,
        _ => usage.map(|u| (u.spent, u.held)),
    };
    let limit = choice.value.ceiling();
    let remaining = match (limit, counters) {
        (Some(0), _) => Some(0),
        (Some(n), Some((used, held))) => Some(n.saturating_sub(used + held)),
        _ => None,
    };
    let deficit = remaining
        .zip(requested)
        .map(|(left, n)| n.saturating_sub(left));
    let demand = usage.and_then(|u| u.forecast_demand);
    let forecast_deficit = remaining
        .zip(demand)
        .map(|(left, n)| n.saturating_sub(left));
    let reason = if choice.value == Setting::Mode(Mode::Deny) {
        Some("policy_denied")
    } else if deficit.is_some_and(|n| n > 0) {
        Some("quota_exceeded")
    } else if limit.is_some() && (remaining.is_none() || requested.is_none()) {
        Some("usage_unknown")
    } else {
        None
    };
    let result = json!({
        "scope":field.scope,"period":field.period,"metric":field.metric,
        "version":edition.version,"time_zone":edition.policy.time_zone,
        "rule_id":choice.rule_id,"value":choice.value,"equal_rule_ids":choice.equal_rule_ids,
        "overridden_rule_ids":choice.overridden_rule_ids,"mandatory_rule_ids":choice.mandatory_rule_ids,
        "spent":counters.map(|v| v.0),"held":counters.map(|v| v.1),
        "remaining":remaining,"requested":requested,"deficit":deficit,"reset":reset,"reason":reason,
        "forecast_demand":demand,"forecast_deficit":forecast_deficit
    });
    (result, remaining, reason)
}

// A single concrete route, not the Cartesian product of all providers, models
// and paths. This is desired Core v1 state for comparison, not an admission.
pub(super) fn simulate(
    history: &[Edition],
    who: &Identity,
    req: &Simulation,
    now: Stamp,
) -> Result<Value, ChangeError> {
    simulate_view(history, who, req, now, None)
}

pub(super) fn simulate_draft(
    history: &[Edition],
    who: &Identity,
    req: &Simulation,
    now: Stamp,
    draft: &Edition,
) -> Result<Value, ChangeError> {
    simulate_view(history, who, req, now, Some(draft))
}

fn simulate_view(
    history: &[Edition],
    who: &Identity,
    req: &Simulation,
    now: Stamp,
    draft: Option<&Edition>,
) -> Result<Value, ChangeError> {
    req.validate(now)?;
    if req.account_id != who.account_id
        || req.user_id.is_some_and(|id| Some(id) != who.user_id)
        || req.team_id.is_some_and(|id| Some(id) != who.team_id)
    {
        return Err(ChangeError::Forbidden);
    }
    if !who.active || now < who.created_at {
        return Ok(denied("account_inactive"));
    }
    let history = &history[..history.partition_point(|v| v.at <= now)];
    let openings = package_openings(history, req, who.created_at)?;
    // Only the all-draft comparison is counterfactual. It keeps counters
    // and expiry, but applies draft limits to them regardless of the pin.
    let package = |scope| match openings.get(&scope).copied() {
        None => Package::Unknown,
        Some(Some(mut opening)) if opening.start + Duration::hours(5) > now => {
            if draft.is_some() {
                opening.index = 0;
            }
            Package::Open(opening)
        }
        _ => Package::Unopened,
    };
    let history = match draft {
        Some(edition) if edition.at <= now => std::slice::from_ref(edition),
        Some(_) => &[],
        None => history,
    };
    if history.is_empty() {
        return Ok(denied("no_policy"));
    }
    let ctx = Context {
        channel: req.channel,
        key_id: req.key_id,
        team_id: req.team_id,
        workspace_id: req.workspace_id,
    };
    let (current, _) = windows::selected(history, who.created_at, Period::Day, now);
    let access_version = &history[current];
    let Some(model) = access_version
        .policy
        .models
        .iter()
        .find(|m| m.id == req.model)
    else {
        return Ok(denied("unknown_model"));
    };
    let Projection {
        access,
        limits: fields,
    } = match project(history, current, model, who, ctx, now, package) {
        Ok(projection) => projection,
        Err(conflict) => {
            let mut result = denied("conflict");
            result["conflict"] = conflict;
            return Ok(result);
        }
    };
    let (mode, access_reason) = effective_access(access.as_ref(), who, now);
    let selected_route = route(model, req, mode);
    let price = selected_route.ok().and_then(|r| r.price_micro_usd);
    let mut blocked = access_reason.or_else(|| match mode {
        Access::Paid if req.consent_until.is_none_or(|t| t <= now) => Some("consent_required"),
        _ => selected_route.err(),
    });
    if mode == Access::Paid
        && price.is_some_and(|n| req.funding_micro_usd.is_none_or(|funds| funds < n))
    {
        blocked.get_or_insert("funding_insufficient");
    }
    let mut limits = Vec::new();
    let mut details = Vec::with_capacity(fields.len());
    let mut remaining_requests: Option<u64> = None;
    let mut quota = None;
    let mut unknown_packages = BTreeSet::new();
    let mut calendar_zone = None;
    let mut mixed_zones = false;
    let mut calendar_rollover = false;
    for bound in fields {
        let LimitChoice {
            field,
            ref choice,
            edition,
            uncertain,
            partial,
        } = bound;
        if uncertain {
            if choice.value.ceiling().is_some() {
                unknown_packages.insert(field.scope);
            }
            continue;
        }
        let requested = match field.metric {
            Metric::Requests => Some(1),
            Metric::Tokens => req.tokens,
            Metric::BudgetMicroUsd => price,
        };
        let package_state = (field.period == Period::Package).then(|| package(field.scope));
        let (record, remaining, reason) = detail(&bound, req, now, requested, package_state);
        details.push(record);
        if field.metric == Metric::Requests
            && let Some(n) = remaining
        {
            remaining_requests = Some(remaining_requests.map_or(n, |v| v.min(n)));
        }
        match reason {
            Some("policy_denied") => blocked = reason,
            Some("quota_exceeded") => quota = reason,
            Some(_) if quota.is_none() => quota = reason,
            _ => {}
        }
        if let Some(value) = choice.value.ceiling() {
            if field.period.calendar() {
                let zone = edition.policy.time_zone;
                mixed_zones |= *calendar_zone.get_or_insert(zone) != zone;
                calendar_rollover |= partial;
            }
            limits.push(json!({
                "scope":field.scope,"id":subject(field,who,req,selected_route.ok()),
                "period":field.period,"metric":field.metric,"value":value,
                "ruleId":choice.rule_id,"overriddenRuleIds":choice.overridden_rule_ids
            }));
        }
    }
    let projection_error = if mixed_zones {
        Some("mixed_time_zones")
    } else if calendar_rollover {
        Some("calendar_rollover")
    } else if !unknown_packages.is_empty() {
        Some("usage_unknown")
    } else {
        None
    };
    let settings = if projection_error.is_some() {
        Value::Null
    } else {
        let mut settings = json!({
            "access":"deny","timeZone":calendar_zone.unwrap_or(access_version.policy.time_zone),"limits":limits,
            "allowedModels":[],"allowedRoutes":[],"allowedProviders":[]
        });
        if let Ok(route) = selected_route
            && blocked.is_none()
        {
            settings["access"] = json!(mode);
            settings["allowedModels"] = json!([route.actual_model]);
            settings["allowedRoutes"] = json!([route.path]);
            settings["allowedProviders"] = json!([route.provider]);
        }
        settings
    };
    let reason = blocked
        .or(quota.filter(|&reason| reason == "quota_exceeded"))
        .or(projection_error)
        .or(quota);
    Ok(json!({
        "allowed":reason.is_none(),"reason":reason,"access":access,"access_version":access_version.version,
        "price_micro_usd":price,"remaining_requests":remaining_requests,"limits":details,"settings":settings,
        "projection_error":projection_error,"unknown_package_scopes":unknown_packages
    }))
}
