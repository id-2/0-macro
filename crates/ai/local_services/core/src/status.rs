//! The state of every service and module, and the reason for it.
//!
//! A service is only called available when it answers and everything it needs
//! does too. A module is never quietly served from the cloud instead: when a
//! service is down, its module says so.

use std::collections::BTreeMap;

use serde::Serialize;
use strum::Display;

use crate::{
    bundle::{Bundle, DataFormats},
    catalog::{Loss, Module, Offline, ServiceId, in_start_order},
    choice::Choice,
    plan::Plan,
};

#[cfg(test)]
mod test;

/// The layout of [`Report`] as JSON. Grows when a field changes meaning.
const SCHEMA: u32 = 1;

/// What the runtime says about one container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// There is no such container.
    Missing,
    /// It ended with this code.
    Exited(i64),
    /// It started and has not answered yet.
    Starting,
    /// It runs and has no health check, so nobody asked whether it answers.
    Running,
    /// It answers its health check.
    Healthy,
    /// It runs and does not answer its health check.
    Unhealthy,
    /// It ends again and again.
    Restarting,
}

/// What the runtime says about every container it knows, by name. `None`: the
/// runtime itself does not answer.
pub type Probes = Option<BTreeMap<String, Probe>>;

/// The state of a service or a module, as people see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Display)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum State {
    /// No chosen module needs it.
    NotChosen,
    /// Chosen and not downloaded or created yet.
    NotInstalled,
    /// Stopped, by hand or together with the installation.
    Stopped,
    /// Starting.
    Starting,
    /// Works.
    Available,
    /// Works, with a named part missing.
    Limited,
    /// Should work and does not.
    Unavailable,
    /// The runtime does not answer, so nothing is known.
    Unknown,
}

/// Why a service is not simply available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Reason {
    /// A person stopped it with a command.
    StoppedByHand,
    /// It ended on its own with this code.
    Ended {
        /// The process's exit code.
        code: i64,
    },
    /// It keeps ending and starting again.
    Restarting,
    /// It runs and does not answer.
    NotAnswering,
    /// A service it cannot work without is down.
    Needs {
        /// The service that has to come back first.
        service: ServiceId,
    },
    /// Services it works without are down.
    Without {
        /// Each one with what is lost meanwhile.
        losses: Vec<Loss>,
    },
    /// It runs, and has no check that would tell whether it answers.
    NotChecked,
}

/// One service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    /// Its name, the same as in its address and in commands.
    pub name: ServiceId,
    /// Its state.
    pub state: State,
    /// Why, unless there is nothing to explain.
    pub reason: Option<Reason>,
    /// The version of the installed set. A new one runs after the next `up`.
    pub version: Option<String>,
    /// The format its data is in now, or the one it will start with.
    pub data_format: Option<String>,
    /// What it does without the internet.
    pub works_offline: Offline,
    /// The name of its own address, for a service that has one.
    pub host: Option<String>,
}

/// One module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleStatus {
    /// Its name.
    pub name: Module,
    /// Its state.
    pub state: State,
    /// Why, unless there is nothing to explain.
    pub reason: Option<Reason>,
    /// What it does without the internet.
    pub works_offline: Offline,
}

/// Everything, for people, the app and other programs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// The layout of this report.
    pub schema: u32,
    /// When this was true, in seconds since 1970.
    pub checked_at: u64,
    /// Whether the program that runs the services answers.
    pub runtime_answers: bool,
    /// The version of the installed set.
    pub version: Option<String>,
    /// Every module.
    pub modules: Vec<ModuleStatus>,
    /// Every service.
    pub services: Vec<ServiceStatus>,
}

type Found = (State, Option<Reason>);

/// What the containers of `service` say, before looking at what it needs.
fn own_state(service: ServiceId, plan: &Plan, probes: &BTreeMap<String, Probe>) -> Found {
    if !plan.contains(service) {
        return (State::NotChosen, None);
    }
    if plan.is_held(service) {
        return (State::Stopped, Some(Reason::StoppedByHand));
    }
    let found = |name: &&str| probes.get(*name).copied().unwrap_or(Probe::Missing);
    let containers = service.service().containers;
    let states = containers.iter().map(|name| match found(name) {
        Probe::Restarting => (State::Unavailable, Some(Reason::Restarting)),
        Probe::Unhealthy => (State::Unavailable, Some(Reason::NotAnswering)),
        Probe::Missing => (State::NotInstalled, None),
        Probe::Exited(_) if plan.is_off() => (State::Stopped, None),
        Probe::Exited(code) => (State::Unavailable, Some(Reason::Ended { code })),
        Probe::Starting => (State::Starting, None),
        Probe::Running => (State::Available, Some(Reason::NotChecked)),
        Probe::Healthy => (State::Available, None),
    });
    states
        .max_by_key(|(state, reason)| (severity(*state), reason.is_some()))
        .unwrap_or((State::Unknown, None))
}

/// Which of several states to show for the whole: the one that explains most.
const fn severity(state: State) -> u8 {
    match state {
        State::Available => 0,
        State::Limited => 1,
        State::Starting => 2,
        State::NotChosen => 3,
        State::Stopped => 4,
        State::NotInstalled => 5,
        State::Unavailable => 6,
        State::Unknown => 7,
    }
}

impl ServiceId {
    /// Whether all of the service's own containers run and answer.
    pub(crate) fn runs(self, probes: &BTreeMap<String, Probe>) -> bool {
        let answers =
            |name: &&str| matches!(probes.get(*name), Some(Probe::Healthy | Probe::Running));
        self.service().containers.iter().all(answers)
    }
}

const fn works(state: State) -> bool {
    matches!(state, State::Available | State::Limited)
}

/// The state that follows from `needs` and `uses`, or `own` when they all work.
fn with_others(
    own: Found,
    needs: &[ServiceId],
    uses: &[Loss],
    states: &BTreeMap<ServiceId, Found>,
) -> Found {
    let state_of = |service: &ServiceId| states.get(service).map_or(State::Unknown, |(s, _)| *s);
    let missing = needs.iter().filter(|need| !works(state_of(need)));
    if let Some(&need) = missing.max_by_key(|need| severity(state_of(need))) {
        // Name the service to repair, not the last one in a chain.
        let root = match states.get(&need) {
            Some((_, Some(Reason::Needs { service }))) => *service,
            _ => need,
        };
        let state = match state_of(&need) {
            State::Starting => State::Starting,
            _ => State::Unavailable,
        };
        return (state, Some(Reason::Needs { service: root }));
    }
    let losses: Vec<Loss> = uses
        .iter()
        .filter(|loss| !works(state_of(&loss.service)))
        .copied()
        .collect();
    if losses.is_empty() {
        own
    } else {
        (State::Limited, Some(Reason::Without { losses }))
    }
}

/// The state of every service, each after the ones it needs.
fn service_states(plan: &Plan, probes: &BTreeMap<String, Probe>) -> BTreeMap<ServiceId, Found> {
    let own: BTreeMap<ServiceId, Found> = ServiceId::all()
        .map(|service| (service, own_state(service, plan, probes)))
        .collect();
    let mut states = own.clone();
    for service in in_start_order(&ServiceId::all().collect()) {
        let Some(found) = own.get(&service) else {
            continue;
        };
        let description = service.service();
        if matches!(found.0, State::Unavailable | State::Starting) {
            // It may be waiting for a service that only its start needs.
            let start = [description.needs, description.starts_with].concat();
            states.insert(service, with_others(found.clone(), &start, &[], &states));
        }
        if !works(found.0) {
            continue;
        }
        // A service nobody chose is not a loss of the one that would use it.
        let uses: Vec<Loss> = description
            .uses
            .iter()
            .filter(|loss| plan.contains(loss.service))
            .copied()
            .collect();
        let found = with_others(found.clone(), description.needs, &uses, &states);
        states.insert(service, found);
    }
    states
}

fn module_state(module: Module, choice: &Choice, states: &BTreeMap<ServiceId, Found>) -> Found {
    if !choice.modules().contains(&module) {
        return (State::NotChosen, None);
    }
    if choice.is_off() {
        return (State::Stopped, None);
    }
    with_others(
        (State::Available, None),
        module.needs(),
        module.uses(),
        states,
    )
}

impl Report {
    /// Put together everything known about an installation. Without a `bundle`
    /// nothing is installed.
    #[must_use]
    pub fn new(
        choice: &Choice,
        bundle: Option<&Bundle>,
        formats: &DataFormats,
        probes: &Probes,
        checked_at: u64,
    ) -> Self {
        let plan = Plan::new(choice);
        let states = match probes {
            Some(probes) => service_states(&plan, probes),
            None => ServiceId::all()
                .map(|service| {
                    let state = if plan.contains(service) {
                        State::Unknown
                    } else {
                        State::NotChosen
                    };
                    (service, (state, None))
                })
                .collect(),
        };
        let version = bundle.map(|bundle| bundle.version.clone());
        let services = states
            .iter()
            .map(|(&name, (state, reason))| ServiceStatus {
                name,
                state: *state,
                reason: reason.clone(),
                version: version.clone(),
                data_format: formats
                    .get(name)
                    .or_else(|| bundle?.data_formats.get(&name))
                    .cloned(),
                works_offline: name.service().offline,
                host: crate::gateway::host(name),
            })
            .collect();
        let modules = Module::all()
            .map(|name| {
                let (state, reason) = match probes {
                    None if choice.modules().contains(&name) => (State::Unknown, None),
                    _ => module_state(name, choice, &states),
                };
                ModuleStatus {
                    name,
                    state,
                    reason,
                    works_offline: name.offline(),
                }
            })
            .collect();
        Self {
            schema: SCHEMA,
            checked_at,
            runtime_answers: probes.is_some(),
            version,
            modules,
            services,
        }
    }

    /// The status of one service.
    #[must_use]
    pub fn service(&self, name: ServiceId) -> Option<&ServiceStatus> {
        self.services.iter().find(|service| service.name == name)
    }
}
