//! The per-user settings file, the opt-out switches, and where events wait to be
//! sent.
//!
<<<<<<< HEAD:tooling/xtask/crates/xtask_local_telemetry/src/config.rs
//! Launch-timing export is off unless `ROX_LOCAL_TELEMETRY` is explicitly on.
//! Unset means off for this local runner ([`Switch::from_env`]). The settings
//! file `~/.config/macro/local-telemetry.toml` is not created by this runner, so
//! a missing file never turns sending on. The file lives outside every repository
//! and is read only by this process, so a token already in it never reaches a
//! commit, a generated env file, or a container's environment. `enabled = false`
//! in it, or `ROX_LOCAL_TELEMETRY=off`, also turns telemetry off; so does `CI`
//! unless the variable is explicitly on. This runner does not write `services =
//! true`; the foreign Grafana copy is a separate switch and stays off.
||||||| 969dd62ca1:tooling/xtask/crates/xtask_local_telemetry/src/config.rs
//! Telemetry is on by default. `~/.config/macro/local-telemetry.toml` holds the
//! endpoint and the token; when it doesn't exist, the sender writes it from
//! Doppler (see [`crate::provision`]). The file lives outside every repository and
//! is read only by this process, so the token never reaches a commit, a generated
//! env file, or a container's environment. `enabled = false` in it, or
//! `ROX_LOCAL_TELEMETRY=off`, turns telemetry off; so does `CI`. `services =
//! true` also forwards the local stack's own telemetry (see [`crate::forwarding`]).
=======
//! Telemetry is on by default. `~/.config/macro/local-telemetry.toml` holds the
//! endpoint and the token; when it doesn't exist, the sender writes it from
//! Doppler (see [`crate::provision`]). The file lives outside every repository and
//! is read only by this process, so the token never reaches a commit, a generated
//! env file, or a container's environment. `enabled = false` in it, or
//! `ROX_LOCAL_TELEMETRY=off`, turns telemetry off; so does `CI`. `services =
//! true` also forwards the local stack's own telemetry (`xtask_local_telemetry`'s
//! `forwarding`).
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b:tooling/local_telemetry_config/src/config.rs

use std::ffi::OsString;
use std::fmt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::MachineName;

#[cfg(test)]
mod test;

const CONFIG_FILE: &str = "macro/local-telemetry.toml";
const BUFFER_DIR: &str = "macro/local-telemetry";
/// Under the buffer directory: what the forwarder container mounts.
const FORWARDER_DIR: &str = "forwarder";
/// Hosts a token may be sent to over plain HTTP: a throwaway Loki on this machine.
const LOOPBACK_HOSTS: &[&str] = &["localhost", "127.0.0.1", "[::1]"];
/// The shared OTLP ingest route, the one CI's `export-ci-telemetry` sends to.
pub const DEFAULT_ENDPOINT: &str = "https://otlp.macro-internal.com";
/// The environment variable that turns telemetry off (or on, under CI).
pub const SWITCH_VAR: &str = "ROX_LOCAL_TELEMETRY";

/// Where settings are read, where events are buffered, and how a missing
/// settings file is provisioned.
#[derive(Clone, Debug)]
pub struct Paths {
    /// The settings file: endpoint, token, or `enabled = false`.
    pub config: PathBuf,
    /// Pending event files, one per recording process.
    pub buffer_dir: PathBuf,
    /// What `ROX_LOCAL_TELEMETRY` and `CI` say.
    pub switch: Switch,
    /// How to write the settings file when it doesn't exist; `None` never writes it.
    pub provision: Option<Provision>,
}

impl Paths {
    /// The XDG locations for the current user, the environment's switch and the
    /// Doppler provisioning, or `None` without a home directory.
    pub fn for_user() -> Option<Self> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let config_home =
            xdg_dir("XDG_CONFIG_HOME").or_else(|| Some(home.clone()?.join(".config")));
        let state_home =
            xdg_dir("XDG_STATE_HOME").or_else(|| Some(home?.join(".local").join("state")));
        Some(Self {
            config: config_home?.join(CONFIG_FILE),
            buffer_dir: state_home?.join(BUFFER_DIR),
            switch: Switch::from_env(),
            // Never create a settings file from this runner. A created file
            // would send; leaving it missing keeps launch timing off.
            provision: None,
        })
    }

    /// Explicit locations, no environment switch and no provisioning: for tests
    /// and callers that manage the settings file themselves.
    pub fn at(config: PathBuf, buffer_dir: PathBuf) -> Self {
        Self {
            config,
            buffer_dir,
            switch: Switch::Default,
            provision: None,
        }
    }

    /// The private directory the stack's forwarder container mounts: its token
    /// and config (`xtask_local_telemetry`'s `forwarding`).
    pub fn forwarder_dir(&self) -> PathBuf {
        self.buffer_dir.join(FORWARDER_DIR)
    }
}

/// What the environment says about telemetry, read once per process.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Switch {
    /// No environment switch was applied. Callers that manage the settings file
    /// themselves use this. An unset `ROX_LOCAL_TELEMETRY` is not this: it is
    /// [`Switch::Off`].
    #[default]
    Default,
    /// `ROX_LOCAL_TELEMETRY=on`: on even under `CI`, if a settings file already
    /// allows it. This runner still does not create that file.
    On,
    /// Off. This is the local runner's default when `ROX_LOCAL_TELEMETRY` is
    /// unset, and also `ROX_LOCAL_TELEMETRY=off` or `CI` without an explicit on.
    /// Nothing is written or sent.
    Off,
}

impl Switch {
    /// Read `ROX_LOCAL_TELEMETRY`, then `CI`. Unset means off: this local runner
    /// does not export launch timing unless the variable is explicitly on.
    pub fn from_env() -> Self {
        let value = |name: &str| {
            std::env::var_os(name)
                .map(|value| value.to_string_lossy().trim().to_ascii_lowercase())
                .filter(|value| !value.is_empty())
        };
        let ci = value("CI").is_some_and(|ci| ci != "0" && ci != "false");
        Self::parse(value(SWITCH_VAR).as_deref(), ci)
    }

    /// Decide from `ROX_LOCAL_TELEMETRY`'s value and whether `CI` is set.
    pub fn parse(switch: Option<&str>, ci: bool) -> Self {
        match switch {
            Some("1" | "on" | "true" | "yes") => Self::On,
            Some("0" | "off" | "false" | "no") | None => Self::Off,
            _ if ci => Self::Off,
            // An unrecognized value is not an opt-in.
            _ => Self::Off,
        }
    }
}

/// A command that prints the ingest token, and the endpoint to pair it with.
#[derive(Clone, Debug)]
pub struct Provision {
    /// Program and arguments; its trimmed stdout is the token.
    pub command: Vec<OsString>,
    /// Written as the file's `endpoint`.
    pub endpoint: String,
}

impl Provision {
    /// The developer's own `doppler login`, reading only the telemetry token from
    /// the `observability` project's `lcl` config. `run_local` downloads the
    /// `local` project, so this value never joins a generated env file. One short
    /// attempt: offline, it fails in seconds on a background thread.
    pub fn doppler() -> Self {
        let args = [
            "doppler",
            "secrets",
            "get",
            "LOCAL_TELEMETRY_TOKEN",
            "--plain",
            "--project",
            "observability",
            "--config",
            "lcl",
            "--no-check-version",
            "--attempts",
            "1",
            "--timeout",
            "5s",
        ];
        Self {
            command: args.iter().map(OsString::from).collect(),
            endpoint: DEFAULT_ENDPOINT.to_owned(),
        }
    }
}

/// XDG says a relative value is invalid and must be ignored.
fn xdg_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
}

/// The OTLP/HTTP collector, a bearer token for it, and what to send.
#[derive(Debug)]
pub struct Config {
    endpoint: String,
    token: Option<Token>,
    traces: bool,
    provisioned: bool,
    services: bool,
    machine: Option<MachineName>,
}

/// What the settings file says.
#[derive(Debug)]
pub enum Setting {
    /// `enabled = false`.
    Off,
    /// No file yet: provision one.
    Missing,
    /// Ready to send.
    On(Config),
}

/// The settings file as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    enabled: Option<bool>,
    endpoint: Option<String>,
    token: Option<String>,
    traces: Option<bool>,
    /// Written by provisioning, which may then replace a token that stops working.
    provisioned: Option<bool>,
    /// Also forward the local stack's own traces, logs and metrics.
    services: Option<bool>,
    /// The machine's name, instead of the short hostname: on forwarded
    /// telemetry and, even without forwarding, on the run events.
    machine: Option<String>,
}

/// A bearer token. Its `Debug` and `Display` never show the value.
pub struct Token(String);

impl Token {
    /// The token itself, for the `Authorization` header or a private file.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(<redacted>)")
    }
}

/// Why a settings file was ignored. No variant carries the file's contents.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file exists but couldn't be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The settings file.
        path: PathBuf,
        /// The read failure.
        source: std::io::Error,
    },
    /// The file isn't valid TOML of the expected shape.
    #[error("{path} is not valid: {message}")]
    Invalid {
        /// The settings file.
        path: PathBuf,
        /// The parser's message, without the source line that could hold the token.
        message: String,
    },
    /// `endpoint` isn't an `http(s)://` URL, or would send a token in the clear.
    #[error(
        "{path}: `endpoint` must be an https:// URL (http:// only for localhost); `enabled = false` turns telemetry off"
    )]
    Endpoint {
        /// The settings file.
        path: PathBuf,
    },
    /// Others on the machine could read the token.
    #[error("{path} holds a token but is readable by others; run `chmod 600` on it")]
    Permissions {
        /// The settings file.
        path: PathBuf,
    },
    /// `machine` isn't a plain name.
    #[error("{path}: `machine` must be 1 to 63 letters, digits, `-` or `_`")]
    Machine {
        /// The settings file.
        path: PathBuf,
    },
}

impl Config {
    /// Read the settings file: [`Setting::Missing`] when it doesn't exist.
    pub fn load(path: &Path) -> Result<Setting, ConfigError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Setting::Missing);
            }
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_owned(),
                    source,
                });
            }
        };
        let file: ConfigFile = toml::from_str(&text).map_err(|error| ConfigError::Invalid {
            path: path.to_owned(),
            message: error.message().to_owned(),
        })?;

        if file.enabled == Some(false) {
            return Ok(Setting::Off);
        }

        let endpoint = file
            .endpoint
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_owned();
        if !endpoint_is_safe(&endpoint) {
            return Err(ConfigError::Endpoint {
                path: path.to_owned(),
            });
        }

        let token = file.token.filter(|token| !token.is_empty()).map(Token);
        if token.is_some() && readable_by_others(path) {
            return Err(ConfigError::Permissions {
                path: path.to_owned(),
            });
        }

        let machine = file
            .machine
            .map(|machine| {
                MachineName::parse(&machine).ok_or_else(|| ConfigError::Machine {
                    path: path.to_owned(),
                })
            })
            .transpose()?;

        Ok(Setting::On(Self {
            endpoint,
            token,
            traces: file.traces.unwrap_or(true),
            provisioned: file.provisioned.unwrap_or(false),
            services: file.services.unwrap_or(false),
            machine,
        }))
    }

    /// Whether provisioning wrote this file, so it may replace a rejected token.
    pub fn provisioned(&self) -> bool {
        self.provisioned
    }

    /// Whether `token` is this config's token.
    pub fn has_token(&self, token: &str) -> bool {
        self.token.as_ref().is_some_and(|own| own.expose() == token)
    }

    /// Whether `other` sends to the same place with the same token and options.
    pub fn same_as(&self, other: &Self) -> bool {
        self.endpoint == other.endpoint
            && self.traces == other.traces
            && self.services == other.services
            && self.machine == other.machine
            && self.token.as_ref().map(Token::expose) == other.token.as_ref().map(Token::expose)
    }

    /// Whether `services = true`: the local stack's own telemetry goes out too.
    pub fn services(&self) -> bool {
        self.services
    }

    /// The `machine` setting, when there is one.
    pub fn machine(&self) -> Option<&MachineName> {
        self.machine.as_ref()
    }

    /// The configured endpoint, without a trailing slash.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// The OTLP logs route, which Loki stores.
    pub fn logs_url(&self) -> String {
        format!("{}/v1/logs", self.endpoint)
    }

    /// The OTLP traces route, when traces are wanted.
    pub fn traces_url(&self) -> Option<String> {
        self.traces.then(|| format!("{}/v1/traces", self.endpoint))
    }

    /// The bearer token, when the file holds one.
    pub fn token(&self) -> Option<&Token> {
        self.token.as_ref()
    }

    /// The bearer token, consuming the config.
    pub fn into_token(self) -> Option<Token> {
        self.token
    }
}

fn endpoint_is_safe(endpoint: &str) -> bool {
    let Ok(url) = url::Url::parse(endpoint) else {
        return false;
    };
    match url.scheme() {
        "https" => url.host().is_some(),
        "http" => url
            .host_str()
            .is_some_and(|host| LOOPBACK_HOSTS.contains(&host)),
        _ => false,
    }
}

fn readable_by_others(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.permissions().mode() & 0o077 != 0)
        .unwrap_or(true)
}
