//! What the installation needs from the computer it runs on.

use std::future::Future;

use crate::{
    bundle::Bundle,
    catalog::ServiceId,
    status::{Probes, Report},
};

/// The program that runs the services: Docker Compose today, another one
/// behind the same port later.
pub trait ServiceRuntime: Send + Sync {
    /// Why it failed.
    type Err: std::error::Error + Send + Sync + 'static;

    /// The state of every container. `None` when the program does not answer.
    fn probe(&self, bundle: &Bundle) -> impl Future<Output = Result<Probes, Self::Err>> + Send;

    /// Create and start exactly `services`, together and without any other
    /// one, and wait until they answer.
    fn start(
        &self,
        bundle: &Bundle,
        services: &[ServiceId],
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;

    /// Stop `services`, in this order. Containers and data stay.
    fn stop(
        &self,
        bundle: &Bundle,
        services: &[ServiceId],
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;
}

/// The installation's files on this computer.
pub trait Store: Send + Sync {
    /// Why it failed.
    type Err: std::error::Error + Send + Sync + 'static;

    /// The installed set's manifest; `None` when nothing is installed.
    fn bundle(&self) -> Result<Option<String>, Self::Err>;
    /// The stored choice of modules.
    fn choice(&self) -> Result<Option<String>, Self::Err>;
    /// Replace the stored choice.
    fn set_choice(&self, text: &str) -> Result<(), Self::Err>;
    /// The data formats services last ran with.
    fn data_formats(&self) -> Result<Option<String>, Self::Err>;
    /// Replace the recorded data formats.
    fn set_data_formats(&self, text: &str) -> Result<(), Self::Err>;
    /// Put the report where the status page and the app read it.
    fn publish(&self, report: &Report) -> Result<(), Self::Err>;
    /// Seconds since 1970, for the report's time.
    fn now(&self) -> u64;
}
