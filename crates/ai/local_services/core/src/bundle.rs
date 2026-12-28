//! What an installed set of services says about itself, and the check that
//! keeps a new version from quietly rewriting data an old one still needs.

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::ServiceId;

#[cfg(test)]
mod test;

/// The manifest's name inside the installed set's directory.
pub const FILE_NAME: &str = "bundle.json";

/// The only manifest layout this version reads.
const SCHEMA: u32 = 1;

/// The manifest of an installed set. Relative paths start at its directory.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bundle {
    schema: u32,
    /// The set's version, shown for every service in it.
    pub version: String,
    /// The Compose project all containers and volumes belong to.
    pub project: String,
    /// Compose files, in order.
    pub compose_files: Vec<PathBuf>,
    /// Files with values for the Compose files.
    #[serde(default)]
    pub env_files: Vec<PathBuf>,
    /// The directory Compose resolves relative paths against.
    pub project_directory: Option<PathBuf>,
    /// The gateway in front of the services.
    pub gateway: GatewaySettings,
    /// The data format of each service that keeps data.
    #[serde(default)]
    pub data_formats: BTreeMap<ServiceId, String>,
}

/// How the gateway of an installed set runs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewaySettings {
    /// The Caddy image, pinned.
    pub image: String,
    /// The Compose network the services are on.
    pub network: String,
    /// Port for `https://…rox.local` on this computer.
    #[serde(default = "https_port")]
    pub https_port: u16,
    /// Port for `http://…rox.localhost` on this computer.
    #[serde(default = "http_port")]
    pub http_port: u16,
    /// The built web app, served at `rox.local`.
    pub app_directory: Option<PathBuf>,
    /// Extra Caddy routes of the app's address, `*.caddy`.
    pub routes_directory: Option<PathBuf>,
}

const fn https_port() -> u16 {
    443
}

const fn http_port() -> u16 {
    80
}

/// Why a manifest cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BundleError {
    /// Not a manifest this version understands.
    #[error("{FILE_NAME} cannot be read: {0}")]
    Unreadable(String),
    /// Written for another version.
    #[error("{FILE_NAME} has layout {0}, this version reads layout {SCHEMA}: update RoxD")]
    OtherSchema(u32),
}

impl Bundle {
    /// Read a manifest.
    pub fn parse(text: &str) -> Result<Self, BundleError> {
        let bundle: Self = serde_json::from_str(text)
            .map_err(|error| BundleError::Unreadable(error.to_string()))?;
        if bundle.schema != SCHEMA {
            return Err(BundleError::OtherSchema(bundle.schema));
        }
        Ok(bundle)
    }
}

/// The data format each service last ran with on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DataFormats(BTreeMap<ServiceId, String>);

/// A service whose data the installed version would rewrite.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{service} is not started: its data is in format {found} and the installed version writes {installed}, after which the earlier version may not open it. Copy the data, then run `roxd local accept-data {service}`"
)]
pub struct FormatChange {
    /// The service.
    pub service: ServiceId,
    /// The format its data is in.
    pub found: String,
    /// The format the installed version writes.
    pub installed: String,
}

impl DataFormats {
    /// The first of `services` whose data `bundle` would rewrite.
    pub fn check(&self, bundle: &Bundle, services: &[ServiceId]) -> Result<(), FormatChange> {
        for &service in services {
            let pair = self.0.get(&service).zip(bundle.data_formats.get(&service));
            if let Some((found, installed)) = pair.filter(|(found, installed)| found != installed) {
                return Err(FormatChange {
                    service,
                    found: found.clone(),
                    installed: installed.clone(),
                });
            }
        }
        Ok(())
    }

    /// The format of `service`'s data, once it has run.
    #[must_use]
    pub fn get(&self, service: ServiceId) -> Option<&String> {
        self.0.get(&service)
    }

    /// Record that `services` run with the formats of `bundle`.
    #[must_use]
    pub fn started(mut self, bundle: &Bundle, services: &[ServiceId]) -> Self {
        for &service in services {
            if let Some(format) = bundle.data_formats.get(&service) {
                self.0.insert(service, format.clone());
            }
        }
        self
    }
}
