//! The modules a person chose to load, and the services they stopped by hand.
//!
//! Kept in [`FILE_NAME`] beside the RoxD config. It never holds the storage
//! mode: that is another file, written by the desktop app alone.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::catalog::{Module, ServiceId};

#[cfg(test)]
mod test;

/// The choice file's name inside the RoxD directory.
pub const FILE_NAME: &str = "local-modules.json";

/// The only layout this version reads and writes.
const SCHEMA: u32 = 1;

/// Which modules run on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChoiceFile {
    schema: u32,
    modules: BTreeSet<Module>,
    #[serde(default)]
    stopped: BTreeSet<ServiceId>,
    #[serde(default)]
    off: bool,
}

/// The chosen modules. Notes are always among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    modules: BTreeSet<Module>,
    stopped: BTreeSet<ServiceId>,
    off: bool,
}

/// Why a choice could not be read or changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChoiceError {
    /// The file is not a choice this version understands. It is left alone.
    #[error("{FILE_NAME} cannot be read: {0}")]
    Unreadable(String),
    /// Written by a newer version.
    #[error("{FILE_NAME} has layout {0}, this version reads layout {SCHEMA}: update RoxD")]
    NewerSchema(u32),
    /// Notes are the module every installation keeps.
    #[error("notes are always loaded and cannot be turned off")]
    NotesAreRequired,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            modules: BTreeSet::from([Module::Notes]),
            stopped: BTreeSet::new(),
            off: false,
        }
    }
}

impl Choice {
    /// Read a stored choice. A file without notes gets them back.
    pub fn parse(text: &str) -> Result<Self, ChoiceError> {
        #[derive(Deserialize)]
        struct Version {
            schema: u32,
        }
        let unreadable = |error: serde_json::Error| ChoiceError::Unreadable(error.to_string());
        let Version { schema } = serde_json::from_str(text).map_err(unreadable)?;
        if schema != SCHEMA {
            return Err(ChoiceError::NewerSchema(schema));
        }
        let ChoiceFile {
            mut modules,
            stopped,
            off,
            ..
        } = serde_json::from_str(text).map_err(unreadable)?;
        modules.insert(Module::Notes);
        Ok(Self {
            modules,
            stopped,
            off,
        })
    }

    /// The text to store.
    #[must_use]
    pub fn render(&self) -> String {
        let file = ChoiceFile {
            schema: SCHEMA,
            modules: self.modules.clone(),
            stopped: self.stopped.clone(),
            off: self.off,
        };
        let mut text = serde_json::to_string_pretty(&file).unwrap_or_default();
        text.push('\n');
        text
    }

    /// The chosen modules.
    #[must_use]
    pub fn modules(&self) -> &BTreeSet<Module> {
        &self.modules
    }

    /// The services a person stopped by hand. They stay stopped until started.
    #[must_use]
    pub fn stopped(&self) -> &BTreeSet<ServiceId> {
        &self.stopped
    }

    /// Whether the person stopped the whole installation. A service that ended
    /// while it is on ended on its own, whatever code it left.
    #[must_use]
    pub const fn is_off(&self) -> bool {
        self.off
    }

    /// The same choice with the installation on or off.
    #[must_use]
    pub const fn switched(mut self, on: bool) -> Self {
        self.off = !on;
        self
    }

    /// Load `module` too.
    #[must_use]
    pub fn with(mut self, module: Module) -> Self {
        self.modules.insert(module);
        self
    }

    /// Stop loading `module`. Its data stays on the disk.
    pub fn without(mut self, module: Module) -> Result<Self, ChoiceError> {
        if module == Module::Notes {
            return Err(ChoiceError::NotesAreRequired);
        }
        self.modules.remove(&module);
        Ok(self)
    }

    /// Keep `service` stopped.
    #[must_use]
    pub fn holding(mut self, service: ServiceId) -> Self {
        self.stopped.insert(service);
        self
    }

    /// Let `service` run again.
    #[must_use]
    pub fn releasing(mut self, service: ServiceId) -> Self {
        self.stopped.remove(&service);
        self
    }
}
