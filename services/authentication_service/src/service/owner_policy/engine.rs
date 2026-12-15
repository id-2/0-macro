use super::*;

#[derive(PartialEq, Serialize)]
pub(super) struct Choice<'a, T> {
    pub value: T,
    pub rule_id: &'a str,
    pub equal_rule_ids: Vec<&'a str>,
    pub overridden_rule_ids: Vec<&'a str>,
    pub mandatory_rule_ids: Vec<&'a str>,
}

#[derive(Default, PartialEq, Serialize)]
pub(super) struct Compiled<'a> {
    pub access: Option<Choice<'a, Access>>,
    pub limits: Vec<(Field, Choice<'a, Setting>)>,
}

#[derive(Clone, Copy)]
pub(super) struct Context {
    pub channel: Channel,
    pub key_id: Option<Uuid>,
    pub team_id: Option<Uuid>,
    pub workspace_id: Option<Uuid>,
}

impl Context {
    fn applies(self, who: &Identity, limit: &Limit) -> bool {
        let subject = match limit.scope {
            Scope::Team => self.team_id,
            Scope::Workspace => self.workspace_id,
            Scope::Profile => who.user_id,
            Scope::Key if limit.id.is_none() => return true,
            Scope::Key => self.key_id,
            _ => return true,
        };
        subject.is_some() && (limit.id.is_none() || limit.id == subject)
    }
}

fn active(from: Option<Stamp>, until: Option<Stamp>, at: Stamp) -> bool {
    from.is_none_or(|start| start <= at) && until.is_none_or(|end| at < end)
}

fn matches_id(id: Option<Uuid>, subject: &str) -> bool {
    id.is_some_and(|id| id.hyphenated().encode_lower(&mut Uuid::encode_buffer()) == subject)
}

fn matches_subject(
    policy: &Policy,
    who: &Identity,
    key_id: Option<Uuid>,
    rule: &Rule,
    at: Stamp,
) -> bool {
    match rule.level {
        Level::Base => who.subscribed_at(at) == (rule.subject == "subscribed"),
        Level::Plan => who.plan == rule.subject && who.expires_at.is_none_or(|t| at < t),
        Level::Type => who.agent == (rule.subject == "agent"),
        Level::Account => matches_id(Some(who.account_id), &rule.subject),
        Level::User => matches_id(who.user_id, &rule.subject),
        Level::Key => rule.account_id == Some(who.account_id) && matches_id(key_id, &rule.subject),
        Level::Group | Level::Category => policy.memberships.iter().any(|m| {
            let name = if rule.level == Level::Group {
                &m.group
            } else {
                &m.category
            };
            m.account_id == who.account_id
                && name.as_ref() == Some(&rule.subject)
                && active(m.starts_at, m.ends_at, at)
        }),
    }
}

fn specificity(r: &Rule) -> (u8, bool) {
    let model = if r.model.is_some() {
        2
    } else {
        u8::from(r.family.is_some())
    };
    (model, r.channel.is_some())
}

// A family in chat and a specific model in all channels are incomparable.
// Apply owner priority only to the Pareto frontier at the winning level.
fn choose<'a, T: Copy + Eq>(
    field: Option<Field>,
    mut candidates: Vec<(&'a Rule, T)>,
    ceiling: impl Fn(T) -> Option<(u64, bool)>,
) -> Result<Choice<'a, T>, Value> {
    candidates.sort_unstable_by(|(a, _), (b, _)| a.id.cmp(&b.id));
    let level = candidates
        .iter()
        .filter(|(r, _)| !r.mandatory)
        .map(|(r, _)| r.level)
        .max();
    let ordinary = |r: &Rule| !r.mandatory && Some(r.level) == level;
    // Within each channel specificity the best model rank dominates all
    // lower ranks. A channel-specific rank can also dominate a general one.
    let mut ranks = [None, None];
    for (r, _) in &candidates {
        if ordinary(r) {
            let (model, channel) = specificity(r);
            let best = &mut ranks[usize::from(channel)];
            *best = (*best).max(Some(model));
        }
    }
    let maximal = |r: &Rule| {
        let (model, channel) = specificity(r);
        ordinary(r)
            && ranks[usize::from(channel)] == Some(model)
            && (channel || ranks[1] < Some(model))
    };
    let priority = candidates
        .iter()
        .filter(|(r, _)| maximal(r))
        .map(|(r, _)| r.priority)
        .max();
    let wins = |r: &Rule| maximal(r) && Some(r.priority) == priority;
    let frontier: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|(r, _)| wins(r))
        .collect();
    if let Some((_, first)) = frontier.first()
        && frontier.iter().any(|(_, v)| v != first)
    {
        let ids: Vec<_> = frontier.iter().map(|(r, _)| &r.id).collect();
        return Err(json!({"field":field,"rule_ids":ids}));
    }
    // Mandatory rules have already been restricted to deny or numeric caps.
    let hard = candidates
        .iter()
        .filter(|(r, _)| r.mandatory)
        .min_by_key(|(_, v)| ceiling(*v));
    let (rule, value) = match (frontier.first(), hard) {
        (Some((_, v)), Some(cap)) if ceiling(*v).is_none() || ceiling(cap.1) <= ceiling(*v) => *cap,
        (Some(winner), _) => *winner,
        (None, Some(cap)) => *cap,
        (None, None) => unreachable!("a non-empty field has a maximal candidate"),
    };
    let mut choice = Choice {
        value,
        rule_id: &rule.id,
        equal_rule_ids: Vec::new(),
        overridden_rule_ids: Vec::new(),
        mandatory_rule_ids: Vec::new(),
    };
    for (r, v) in candidates {
        if r.mandatory {
            choice.mandatory_rule_ids.push(&r.id);
        } else if r.id != rule.id {
            if v == value && wins(r) {
                choice.equal_rule_ids.push(&r.id);
            } else {
                choice.overridden_rule_ids.push(&r.id);
            }
        }
    }
    Ok(choice)
}

pub(super) fn compile<'a>(
    policy: &'a Policy,
    who: &Identity,
    model: &Model,
    ctx: Context,
    at: Stamp,
) -> Result<Compiled<'a>, Value> {
    compile_selected(policy, who, model, ctx, at, true, |_| true)
}

pub(super) fn compile_selected<'a>(
    policy: &'a Policy,
    who: &Identity,
    model: &Model,
    ctx: Context,
    at: Stamp,
    include_access: bool,
    include_limit: impl Fn(Field) -> bool,
) -> Result<Compiled<'a>, Value> {
    let mut access = Vec::new();
    let mut limits = BTreeMap::<Field, Vec<_>>::new();
    for r in &policy.rules {
        if r.channel.is_some_and(|channel| channel != ctx.channel)
            || r.model.as_ref().is_some_and(|id| id != &model.id)
            || r.family
                .as_ref()
                .is_some_and(|family| family != &model.family)
            || !active(r.starts_at, r.ends_at, at)
            || !matches_subject(policy, who, ctx.key_id, r, at)
        {
            continue;
        }
        if include_access && let Some(a) = r.access {
            access.push((r, a));
        }
        for limit in &r.limits {
            let field = limit.field();
            if include_limit(field)
                && limit.value != Setting::Mode(Mode::Inherit)
                && ctx.applies(who, limit)
            {
                limits.entry(field).or_default().push((r, limit.value));
            }
        }
    }
    let access = if access.is_empty() {
        None
    } else {
        Some(choose(None, access, |a| {
            (a == Access::Deny).then_some((0, false))
        })?)
    };
    let limits = limits
        .into_iter()
        .map(|(field, values)| {
            // Explicit denial also forbids requests whose cost would be zero.
            choose(Some(field), values, |v| {
                v.ceiling().map(|n| (n, v != Setting::Mode(Mode::Deny)))
            })
            .map(|choice| (field, choice))
        })
        .collect::<Result<_, _>>()?;
    Ok(Compiled { access, limits })
}
