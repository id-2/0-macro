//! What should run for a choice, and what one stopped service takes with it.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::{
    catalog::{Module, ServiceId, in_start_order},
    choice::Choice,
};

#[cfg(test)]
mod test;

/// The services a choice needs, needs first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    chosen: Vec<ServiceId>,
    held: BTreeSet<ServiceId>,
    off: bool,
}

/// What stops working when one service stops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Impact {
    /// The service itself.
    pub service: ServiceId,
    /// Services that cannot work without it.
    pub services: Vec<ServiceId>,
    /// Modules that cannot work without it.
    pub modules: Vec<Module>,
    /// Modules that keep working, with what each one loses.
    pub limited: Vec<ModuleLoss>,
    /// Everything lost in the modules and services that keep working.
    pub losses: BTreeSet<&'static str>,
}

/// A module that works without a service, and what it loses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModuleLoss {
    /// The module.
    pub module: Module,
    /// What does not work until the service is back.
    pub lost: &'static str,
}

impl Plan {
    /// The plan for `choice`.
    #[must_use]
    pub fn new(choice: &Choice) -> Self {
        let wanted: BTreeSet<ServiceId> = choice
            .modules()
            .iter()
            .flat_map(|module| module.services())
            .collect();
        Self {
            chosen: in_start_order(&wanted),
            held: choice.stopped().clone(),
            off: choice.is_off(),
        }
    }

    /// Every service the choice needs, stopped by hand or not, needs first.
    #[must_use]
    pub fn chosen(&self) -> &[ServiceId] {
        &self.chosen
    }

    /// Whether the choice needs `service`.
    #[must_use]
    pub fn contains(&self, service: ServiceId) -> bool {
        self.chosen.contains(&service)
    }

    /// Whether a person stopped `service` by hand.
    #[must_use]
    pub fn is_held(&self, service: ServiceId) -> bool {
        self.held.contains(&service)
    }

    /// Whether `service` should run.
    #[must_use]
    pub fn runs(&self, service: ServiceId) -> bool {
        !self.off && self.contains(service) && !self.is_held(service)
    }

    /// Whether a person stopped the whole installation.
    #[must_use]
    pub const fn is_off(&self) -> bool {
        self.off
    }

    /// The services to start, needs first. None while everything is stopped.
    #[must_use]
    pub fn to_start(&self) -> Vec<ServiceId> {
        let running = |service: &ServiceId| self.runs(*service);
        self.chosen.iter().copied().filter(running).collect()
    }

    /// The services to stop, those that need others first.
    #[must_use]
    pub fn to_stop(&self) -> Vec<ServiceId> {
        let everything = in_start_order(&ServiceId::all().collect());
        everything
            .into_iter()
            .rev()
            .filter(|service| !self.runs(*service))
            .collect()
    }

    /// Memory the chosen services take right after the start, in MiB.
    #[must_use]
    pub fn memory_mib(&self) -> u32 {
        self.to_start()
            .iter()
            .map(|service| u32::from(service.service().memory_mib))
            .sum()
    }

    /// What stops working in this plan when `service` stops.
    #[must_use]
    pub fn impact(&self, choice: &Choice, service: ServiceId) -> Impact {
        let depends = |other: ServiceId| other == service || other.depends_on(service);
        let dependants = |other: &ServiceId| *other != service && depends(*other);
        let (modules, others): (Vec<Module>, Vec<Module>) = choice
            .modules()
            .iter()
            .partition(|module| module.needs().iter().any(|need| depends(*need)));
        let limited: Vec<ModuleLoss> = others
            .into_iter()
            .flat_map(|module| module.uses().iter().map(move |loss| (module, loss)))
            .filter(|(_, loss)| depends(loss.service))
            .map(|(module, loss)| ModuleLoss {
                module,
                lost: loss.lost,
            })
            .collect();
        let working = self.chosen.iter().filter(|other| !depends(**other));
        let losses = working
            .flat_map(|other| other.service().uses)
            .filter(|loss| depends(loss.service))
            .map(|loss| loss.lost)
            .chain(limited.iter().map(|loss| loss.lost))
            .collect();
        Impact {
            service,
            losses,
            services: self.chosen.iter().copied().filter(dependants).collect(),
            modules,
            limited,
        }
    }
}
