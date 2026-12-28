//! The commands of a local installation, over its two ports.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::{
    bundle::{Bundle, BundleError, DataFormats, FormatChange},
    catalog::{Module, ServiceId, in_start_order, start_waves},
    choice::{Choice, ChoiceError},
    plan::{Impact, Plan},
    ports::{ServiceRuntime, Store},
    status::Report,
    uri::Command,
};

#[cfg(test)]
mod test;

/// Why a command was not carried out.
#[derive(Debug, thiserror::Error)]
pub enum LocalError {
    /// There is no installed set.
    #[error("no local services are installed on this computer")]
    NotInstalled,
    /// The choice file or the wanted choice is not valid.
    #[error(transparent)]
    Choice(#[from] ChoiceError),
    /// The installed set's manifest is not valid.
    #[error(transparent)]
    Bundle(#[from] BundleError),
    /// Starting would rewrite data.
    #[error(transparent)]
    FormatChange(#[from] FormatChange),
    /// The record of data formats is damaged, so no start is known to be safe.
    #[error("the record of data formats cannot be read: {0}")]
    DataFormats(String),
    /// No chosen module uses the service.
    #[error("no loaded module uses {0}; load a module that does")]
    NotChosen(ServiceId),
    /// One service cannot run while the installation is stopped.
    #[error("everything is stopped; run `roxd local up` first")]
    Off,
    /// The program that runs the services does not answer.
    #[error("the program that runs the services does not answer; is it started?")]
    RuntimeSilent,
    /// A file could not be read or written.
    #[error("a file of the local installation")]
    Store(rootcause::Report),
    /// The program that runs the services refused.
    #[error("the program that runs the services")]
    Runtime(rootcause::Report),
}

fn store<E: std::error::Error + Send + Sync + 'static>(error: E) -> LocalError {
    LocalError::Store(rootcause::Report::new(error).into_dynamic())
}

fn runtime<E: std::error::Error + Send + Sync + 'static>(error: E) -> LocalError {
    LocalError::Runtime(rootcause::Report::new(error).into_dynamic())
}

fn waits_for(service: ServiceId, others: &BTreeSet<ServiceId>) -> bool {
    let waited = in_start_order(&BTreeSet::from([service]));
    waited.iter().any(|waited| others.contains(waited))
}

/// What a change of the choice will do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Services that will run, needs first.
    pub start: Vec<ServiceId>,
    /// Services that will not run.
    pub stop: Vec<ServiceId>,
    /// Memory the running services take right after the start, in MiB.
    pub memory_mib: u32,
}

impl Change {
    fn new(plan: &Plan) -> Self {
        Self {
            start: plan.to_start(),
            stop: plan.to_stop(),
            memory_mib: plan.memory_mib(),
        }
    }
}

/// A local installation.
#[derive(Debug)]
pub struct LocalServices<R, S> {
    runtime: R,
    store: S,
}

impl<R: ServiceRuntime, S: Store> LocalServices<R, S> {
    /// The installation behind these ports.
    pub const fn new(runtime: R, store: S) -> Self {
        Self { runtime, store }
    }

    /// The stored choice, or notes alone when there is none.
    pub fn choice(&self) -> Result<Choice, LocalError> {
        match self.store.choice().map_err(store)? {
            Some(text) => Ok(Choice::parse(&text)?),
            None => Ok(Choice::default()),
        }
    }

    fn save(&self, choice: &Choice) -> Result<(), LocalError> {
        self.store.set_choice(&choice.render()).map_err(store)
    }

    /// The installed set, if there is one.
    pub fn installed(&self) -> Result<Option<Bundle>, LocalError> {
        let text = self.store.bundle().map_err(store)?;
        Ok(text.as_deref().map(Bundle::parse).transpose()?)
    }

    fn bundle(&self) -> Result<Bundle, LocalError> {
        self.installed()?.ok_or(LocalError::NotInstalled)
    }

    fn formats(&self) -> Result<DataFormats, LocalError> {
        match self.store.data_formats().map_err(store)? {
            Some(text) => serde_json::from_str(&text)
                .map_err(|error| LocalError::DataFormats(error.to_string())),
            None => Ok(DataFormats::default()),
        }
    }

    fn save_formats(&self, formats: &DataFormats) -> Result<(), LocalError> {
        let text = serde_json::to_string_pretty(formats)
            .map_err(|error| LocalError::DataFormats(error.to_string()))?;
        self.store.set_data_formats(&text).map_err(store)
    }

    /// What the stored choice runs when the installation is on.
    pub fn plan(&self) -> Result<Change, LocalError> {
        Ok(Change::new(&Plan::new(&self.choice()?.switched(true))))
    }

    /// Look at everything, publish the result and return it.
    pub async fn status(&self) -> Result<Report, LocalError> {
        let choice = self.choice()?;
        let bundle = self.installed()?;
        let probes = match &bundle {
            Some(bundle) => self.runtime.probe(bundle).await.map_err(runtime)?,
            None => Some(Default::default()),
        };
        let report = Report::new(
            &choice,
            bundle.as_ref(),
            &self.formats()?,
            &probes,
            self.store.now(),
        );
        self.store.publish(&report).map_err(store)?;
        Ok(report)
    }

    /// Make what runs match the stored choice.
    pub async fn up(&self) -> Result<Change, LocalError> {
        self.apply(self.choice()?.switched(true)).await
    }

    /// Store `choice` and make what runs match it. A start that would rewrite
    /// data is refused before anything is stored; one that fails half way keeps
    /// the new choice, so `up` can be repeated.
    async fn apply(&self, choice: Choice) -> Result<Change, LocalError> {
        let bundle = self.bundle()?;
        let change = Change::new(&Plan::new(&choice));
        self.formats()?.check(&bundle, &change.start)?;
        self.save(&choice)?;
        // A start that fails must not leave running what was just turned off.
        let started = self.start_checked(&bundle, &change.start).await;
        let stopped = self.runtime.stop(&bundle, &change.stop).await;
        started?;
        stopped.map_err(runtime)?;
        Ok(change)
    }

    /// Start `services` unless that would rewrite data of an earlier version.
    /// The new formats are recorded before the start: from then on the data may
    /// already be rewritten, also when the start fails half way.
    async fn start_checked(
        &self,
        bundle: &Bundle,
        services: &[ServiceId],
    ) -> Result<(), LocalError> {
        let formats = self.formats()?;
        formats.check(bundle, services)?;
        self.save_formats(&formats.started(bundle, services))?;
        // One service that does not come up must not keep the others off: only
        // those that wait for it are left out, and the first failure is told.
        let mut failed = BTreeSet::new();
        let mut outcome = Ok(());
        for wave in start_waves(services) {
            let ready: Vec<ServiceId> = wave
                .into_iter()
                .filter(|service| !waits_for(*service, &failed))
                .collect();
            let Err(error) = self.runtime.start(bundle, &ready).await else {
                continue;
            };
            outcome = outcome.and(Err(runtime(error)));
            let probes = self.runtime.probe(bundle).await.map_err(runtime)?;
            let Some(probes) = probes else {
                return Err(LocalError::RuntimeSilent);
            };
            failed.extend(ready.into_iter().filter(|service| !service.runs(&probes)));
        }
        outcome
    }

    /// Stop everything. The choice and the data stay.
    pub async fn down(&self) -> Result<(), LocalError> {
        self.apply(self.choice()?.switched(false)).await.map(drop)
    }

    /// Load `module` and start every loaded one.
    pub async fn load(&self, module: Module) -> Result<Change, LocalError> {
        let choice = self.choice()?.with(module).switched(true);
        self.apply(choice).await
    }

    /// Stop loading `module` and stop what only it needed. Its data stays, and
    /// an installation that is stopped stays stopped.
    pub async fn unload(&self, module: Module) -> Result<Change, LocalError> {
        let choice = self.choice()?.without(module)?;
        self.apply(choice).await
    }

    /// The choice, if `service` can be started on its own under it.
    fn startable(&self, service: ServiceId) -> Result<Choice, LocalError> {
        let choice = self.choice()?;
        if !Plan::new(&choice).contains(service) {
            return Err(LocalError::NotChosen(service));
        }
        if choice.is_off() {
            return Err(LocalError::Off);
        }
        Ok(choice)
    }

    /// Start a service that was stopped, with what it needs.
    pub async fn start(&self, service: ServiceId) -> Result<Vec<ServiceId>, LocalError> {
        let bundle = self.bundle()?;
        let choice = self.startable(service)?;
        let services = in_start_order(&BTreeSet::from([service]));
        let choice = services.iter().copied().fold(choice, Choice::releasing);
        self.formats()?.check(&bundle, &services)?;
        self.save(&choice)?;
        self.start_checked(&bundle, &services).await?;
        Ok(services)
    }

    /// Stop one service and keep it stopped. The others run on; the answer
    /// says which of them no longer work.
    pub async fn stop(&self, service: ServiceId) -> Result<Impact, LocalError> {
        let bundle = self.bundle()?;
        let impact = self.impact(service)?;
        self.runtime
            .stop(&bundle, &[service])
            .await
            .map_err(runtime)?;
        self.save(&self.choice()?.holding(service))?;
        Ok(impact)
    }

    /// What would stop working without `service`.
    pub fn impact(&self, service: ServiceId) -> Result<Impact, LocalError> {
        let choice = self.choice()?;
        let plan = Plan::new(&choice);
        if !plan.contains(service) {
            return Err(LocalError::NotChosen(service));
        }
        Ok(plan.impact(&choice, service))
    }

    /// Record that a copy of `service`'s data exists and the installed version
    /// may rewrite it.
    pub fn accept_data(&self, service: ServiceId) -> Result<(), LocalError> {
        let bundle = self.bundle()?;
        self.save_formats(&self.formats()?.started(&bundle, &[service]))
    }

    /// What a link would do, in one sentence for the question to the person.
    pub fn describe(&self, command: Command) -> Result<String, LocalError> {
        Ok(match command {
            Command::ShowAll => "Show every service".to_owned(),
            Command::Show(service) => format!("Show {service}"),
            Command::Start(service) => {
                self.startable(service)?;
                format!("Start {service} and what it needs")
            }
            Command::Stop(service) => {
                let impact = self.impact(service)?;
                let modules: Vec<String> = impact.modules.iter().map(Module::to_string).collect();
                let losses: Vec<&str> = impact.losses.into_iter().collect();
                let mut text = format!("Stop {service}.");
                if modules.is_empty() && losses.is_empty() {
                    text.push_str(" Every loaded module keeps working");
                } else {
                    text.push_str(" Until it is started these do not work: ");
                    let parts = [modules.join(", "), losses.join(", ")];
                    let parts: Vec<&str> = parts
                        .iter()
                        .map(String::as_str)
                        .filter(|part| !part.is_empty())
                        .collect();
                    text.push_str(&parts.join("; "));
                }
                text
            }
            Command::Load(module) => {
                let choice = self.choice()?;
                let off = choice.is_off();
                let plan = Plan::new(&choice.with(module).switched(true));
                let others = if off {
                    " and start every loaded module"
                } else {
                    ""
                };
                format!(
                    "Load {module}{others}. All services together will take about {} MiB of memory",
                    plan.memory_mib()
                )
            }
            Command::Unload(module) => format!("Stop loading {module}. Its data stays"),
        })
    }
}
