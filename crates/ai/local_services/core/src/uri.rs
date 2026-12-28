//! `rox:///services/…` commands.
//!
//! The scheme, its registration and every other path under it belong to the
//! desktop app's navigation plugin; only the `services` path is defined here.
//! Any web page can open such a link, so a command that changes something is
//! never carried out from the link alone ([`Command::needs_confirmation`]), no
//! command deletes data, and none touches the storage mode.
//!
//! | Link | Command |
//! | --- | --- |
//! | `rox:///services` | show every service |
//! | `rox:///services/<service>` | show one service |
//! | `rox:///services/<service>/start`, `/stop` | start or stop one service |
//! | `rox:///services/modules/<module>/load`, `/unload` | change the choice |

use strum::{Display, EnumString};
use url::Url;

use crate::catalog::{Module, ServiceId};

#[cfg(test)]
mod test;

/// The app's own scheme.
const SCHEME: &str = "rox";
/// The path space this module owns.
const ROOT: &str = "services";
/// The segment that names modules instead of services.
const MODULES: &str = "modules";
/// Longer than any command, short enough to refuse junk before parsing it.
const MAX_LENGTH: usize = 256;

/// What a link asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Show the state of everything.
    ShowAll,
    /// Show the state of one service.
    Show(ServiceId),
    /// Start a stopped service.
    Start(ServiceId),
    /// Stop one service and keep it stopped.
    Stop(ServiceId),
    /// Load a module.
    Load(Module),
    /// Stop loading a module; its data stays.
    Unload(Module),
}

/// Why a link is not a command.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UriError {
    /// Not a link, or not one of the `services` links.
    #[error("not a rox:///services link")]
    NotAServicesLink,
    /// A service or module this version does not know.
    #[error("unknown service or module `{0}`")]
    UnknownName(String),
    /// A known name with an action that does not exist.
    #[error("unknown action `{0}`")]
    UnknownAction(String),
    /// Commands take no parameters, so a link that carries some is refused.
    #[error("a services link takes no parameters")]
    Parameters,
}

#[derive(Debug, Clone, Copy, EnumString, Display)]
#[strum(serialize_all = "kebab-case")]
enum ServiceAction {
    Start,
    Stop,
}

#[derive(Debug, Clone, Copy, EnumString, Display)]
#[strum(serialize_all = "kebab-case")]
enum ModuleAction {
    Load,
    Unload,
}

fn named<T: std::str::FromStr>(name: &str) -> Result<T, UriError> {
    name.parse()
        .map_err(|_| UriError::UnknownName(name.to_owned()))
}

fn action<T: std::str::FromStr>(name: &str) -> Result<T, UriError> {
    name.parse()
        .map_err(|_| UriError::UnknownAction(name.to_owned()))
}

impl Command {
    /// Read a link. `rox://services/…` means the same as `rox:///services/…`.
    pub fn parse(link: &str) -> Result<Self, UriError> {
        if link.len() > MAX_LENGTH {
            return Err(UriError::NotAServicesLink);
        }
        let url = Url::parse(link).map_err(|_| UriError::NotAServicesLink)?;
        let has_authority = !url.username().is_empty() || url.port().is_some();
        if url.scheme() != SCHEME || has_authority {
            return Err(UriError::NotAServicesLink);
        }
        let host = url.host_str().unwrap_or_default();
        let segments: Vec<&str> = std::iter::once(host)
            .chain(url.path().split('/'))
            .filter(|segment| !segment.is_empty())
            .collect();
        let Some((&ROOT, rest)) = segments.split_first() else {
            return Err(UriError::NotAServicesLink);
        };
        if url.query().is_some() || url.fragment().is_some() {
            return Err(UriError::Parameters);
        }
        match rest {
            [] => Ok(Self::ShowAll),
            [MODULES, module, verb] => {
                let module = named(module)?;
                Ok(match action(verb)? {
                    ModuleAction::Load => Self::Load(module),
                    ModuleAction::Unload => Self::Unload(module),
                })
            }
            [service] => Ok(Self::Show(named(service)?)),
            [service, verb] => {
                let service = named(service)?;
                Ok(match action(verb)? {
                    ServiceAction::Start => Self::Start(service),
                    ServiceAction::Stop => Self::Stop(service),
                })
            }
            [_, _, extra, ..] => Err(UriError::UnknownAction((*extra).to_owned())),
        }
    }

    /// The link for this command.
    #[must_use]
    pub fn link(self) -> String {
        let path = match self {
            Self::ShowAll => String::new(),
            Self::Show(service) => format!("/{service}"),
            Self::Start(service) => format!("/{service}/{}", ServiceAction::Start),
            Self::Stop(service) => format!("/{service}/{}", ServiceAction::Stop),
            Self::Load(module) => format!("/{MODULES}/{module}/{}", ModuleAction::Load),
            Self::Unload(module) => format!("/{MODULES}/{module}/{}", ModuleAction::Unload),
        };
        format!("{SCHEME}:///{ROOT}{path}")
    }

    /// Whether the person has to agree before this runs.
    #[must_use]
    pub const fn needs_confirmation(self) -> bool {
        match self {
            Self::ShowAll | Self::Show(_) => false,
            Self::Start(_) | Self::Stop(_) | Self::Load(_) | Self::Unload(_) => true,
        }
    }
}
