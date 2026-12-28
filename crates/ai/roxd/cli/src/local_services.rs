//! `roxd local`: the services of a local installation.
//!
//! What they are, how they depend on each other and what a command does is in
//! `local_services_core`; this module only reads arguments and prints.

use std::{path::PathBuf, time::Duration};

use clap::Subcommand;
use local_services_core::{
    catalog::{Module, Offline, ServiceId},
    gateway,
    service::{Change, LocalError, LocalServices},
    status::{Reason, Report, State},
    uri::{self, UriError},
};
use local_services_outbound::{
    compose::Compose,
    files::{FileError, Files},
};
use serde::Serialize;

use crate::config::macrod_directory;

#[cfg(test)]
mod test;

/// How often `watch` looks at the services. The status page calls an answer
/// old after three missed looks.
const WATCH_EVERY: Duration = Duration::from_secs(5);

/// What `roxd local` does.
#[derive(Debug, Subcommand)]
pub(crate) enum LocalCommand {
    /// Show every module and service, and why something does not work.
    Status {
        /// Print the report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Keep the status page and its data up to date until stopped.
    Watch,
    /// Show what the chosen modules run and the memory they take.
    Plan,
    /// Make what runs match the chosen modules.
    Up,
    /// Stop everything. The choice and the data stay.
    Down,
    /// Load a module and start every loaded one.
    Load {
        /// Module name, as `status` prints it.
        module: Module,
    },
    /// Stop loading a module. Its data stays.
    Unload {
        /// Module name, as `status` prints it.
        module: Module,
    },
    /// Start one stopped service and what it needs.
    Start {
        /// Service name, as `status` prints it.
        service: ServiceId,
    },
    /// Stop one service and say what no longer works.
    Stop {
        /// Service name, as `status` prints it.
        service: ServiceId,
    },
    /// Carry out a `rox:///services/…` link. One that changes something is
    /// only described until `--confirmed` says that the person agreed.
    Open {
        /// The link.
        link: String,
        /// The person agreed to this command.
        #[arg(long)]
        confirmed: bool,
    },
    /// Print the lines that `*.rox.local` needs in the hosts file. Changes
    /// nothing.
    Hosts,
    /// Allow the installed version to rewrite a service's data, after you made
    /// a copy.
    AcceptData {
        /// Service name, as `status` prints it.
        service: ServiceId,
    },
}

/// Why `roxd local` failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum LocalCommandError {
    /// The installation refused or failed.
    #[error(transparent)]
    Local(#[from] LocalError),
    /// The link is not a command.
    #[error(transparent)]
    Link(#[from] UriError),
    /// The person's home directory is not known.
    #[error("the RoxD directory cannot be found")]
    NoHome,
    /// The RoxD directory has no absolute path.
    #[error("the RoxD directory cannot be found")]
    Directory(#[source] std::io::Error),
    /// Another command's lock could not be waited for.
    #[error("the installation cannot be locked")]
    Lock(#[from] FileError),
    /// The answer could not be printed.
    #[error("the answer cannot be written as JSON")]
    Json(#[from] serde_json::Error),
}

/// `error` and everything behind it on one line, for a person at a terminal.
pub(crate) fn with_causes(error: &LocalCommandError) -> String {
    let mut texts = vec![error.to_string()];
    let mut cause = std::error::Error::source(error);
    if let LocalCommandError::Local(LocalError::Store(report) | LocalError::Runtime(report)) = error
    {
        texts.push(report.format_current_context().to_string());
        cause = report.current_context_error_source();
    }
    texts.extend(std::iter::successors(cause, |error| error.source()).map(ToString::to_string));
    texts.join(": ")
}

type Local = LocalServices<Compose, Files>;

impl LocalCommand {
    /// Whether it changes the installation, so that two never run at once.
    fn changes(&self) -> bool {
        match self {
            Self::Status { .. } | Self::Watch | Self::Plan | Self::Hosts => false,
            // A link is only described until the person agrees.
            Self::Open { confirmed, .. } => *confirmed,
            Self::Up
            | Self::Down
            | Self::Load { .. }
            | Self::Unload { .. }
            | Self::Start { .. }
            | Self::Stop { .. }
            | Self::AcceptData { .. } => true,
        }
    }
}

/// What `open` prints for a link that waits for the person's yes.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Question {
    link: String,
    needs_confirmation: bool,
    question: String,
}

/// Run one command and return what it prints.
pub(crate) async fn run(
    command: LocalCommand,
    home: Option<PathBuf>,
) -> Result<String, LocalCommandError> {
    let home = home
        .or_else(macrod_directory)
        .ok_or(LocalCommandError::NoHome)?;
    // Docker Compose resolves relative paths against another directory.
    let home = std::path::absolute(home).map_err(LocalCommandError::Directory)?;
    let files = Files::new(home);
    let changes = command.changes();
    let _lock = changes.then(|| files.lock()).transpose()?;
    let local: Local = LocalServices::new(Compose::new(files.clone()), files);
    let answer = carry_out(&local, command).await;
    // The page shows the result, also of a command that failed half way.
    if changes && let Err(error) = local.status().await {
        eprintln!("roxd local: the status page is not up to date: {error}");
    }
    answer
}

async fn carry_out(local: &Local, command: LocalCommand) -> Result<String, LocalCommandError> {
    match command {
        LocalCommand::Status { json } => {
            let report = local.status().await?;
            if json {
                Ok(serde_json::to_string_pretty(&report)?)
            } else {
                Ok(table(&report))
            }
        }
        LocalCommand::Watch => loop {
            // One failed look must not end the watch: the page then says that
            // its data is old, which is true.
            if let Err(error) = local.status().await {
                eprintln!("roxd local watch: {error}");
            }
            tokio::time::sleep(WATCH_EVERY).await;
        },
        LocalCommand::Plan => Ok(changed(&local.plan()?)),
        LocalCommand::Up => Ok(changed(&local.up().await?)),
        LocalCommand::Down => {
            local.down().await?;
            Ok("Everything is stopped. The data stays on the disk.".to_owned())
        }
        LocalCommand::Load { module } => Ok(changed(&local.load(module).await?)),
        LocalCommand::Unload { module } => Ok(changed(&local.unload(module).await?)),
        LocalCommand::Start { service } => {
            local.start(service).await?;
            Ok(format!("{service} runs."))
        }
        LocalCommand::Stop { service } => {
            let text = local.describe(uri::Command::Stop(service))?;
            local.stop(service).await?;
            Ok(format!("Done: {text}."))
        }
        LocalCommand::Open { link, confirmed } => open(local, &link, confirmed).await,
        LocalCommand::Hosts => Ok(gateway::hosts_lines().trim_end().to_owned()),
        LocalCommand::AcceptData { service } => {
            local.accept_data(service)?;
            Ok(format!(
                "{service} may use the installed version's data format."
            ))
        }
    }
}

async fn open(local: &Local, link: &str, confirmed: bool) -> Result<String, LocalCommandError> {
    let command = uri::Command::parse(link)?;
    if command.needs_confirmation() && !confirmed {
        return Ok(serde_json::to_string_pretty(&Question {
            link: command.link(),
            needs_confirmation: true,
            question: local.describe(command)?,
        })?);
    }
    match command {
        uri::Command::ShowAll | uri::Command::Show(_) => {}
        uri::Command::Start(service) => drop(local.start(service).await?),
        uri::Command::Stop(service) => drop(local.stop(service).await?),
        uri::Command::Load(module) => drop(local.load(module).await?),
        uri::Command::Unload(module) => drop(local.unload(module).await?),
    }
    let report = local.status().await?;
    let one = match command {
        uri::Command::Show(name) | uri::Command::Start(name) | uri::Command::Stop(name) => {
            report.service(name)
        }
        _ => None,
    };
    Ok(match one {
        Some(service) => serde_json::to_string_pretty(service)?,
        None => serde_json::to_string_pretty(&report)?,
    })
}

fn names(services: &[ServiceId]) -> String {
    let names: Vec<String> = services.iter().map(ServiceId::to_string).collect();
    names.join(", ")
}

fn changed(change: &Change) -> String {
    if change.start.is_empty() {
        return "Saved. Everything is stopped; `roxd local up` starts it.".to_owned();
    }
    format!(
        "Runs: {}.\nMemory right after the start: about {} MiB.",
        names(&change.start),
        change.memory_mib
    )
}

fn explain(reason: Option<&Reason>) -> String {
    match reason {
        None => String::new(),
        Some(Reason::StoppedByHand) => "stopped by a command".to_owned(),
        Some(Reason::Ended { code }) => format!("ended on its own with code {code}"),
        Some(Reason::Restarting) => "keeps ending and starting again".to_owned(),
        Some(Reason::NotAnswering) => "runs and does not answer".to_owned(),
        Some(Reason::Needs { service }) => format!("waits for {service}"),
        Some(Reason::Without { losses }) => {
            let losses: Vec<String> = losses
                .iter()
                .map(|loss| format!("no {} without {}", loss.lost, loss.service))
                .collect();
            losses.join("; ")
        }
        Some(Reason::NotChecked) => "runs; it has no check of its own".to_owned(),
    }
}

const fn offline(offline: Offline) -> &'static str {
    match offline {
        Offline::Yes => "yes",
        Offline::Partly(_) => "partly",
        Offline::No(_) => "no",
    }
}

fn table(report: &Report) -> String {
    let mut lines = Vec::new();
    if !report.runtime_answers {
        lines.push("The program that runs the services does not answer.".to_owned());
    }
    if report.version.is_none() {
        lines.push("No local services are installed on this computer.".to_owned());
    }
    lines.push(format!("{:<16} {:<14} WHY", "MODULE", "STATE"));
    for module in &report.modules {
        let why = explain(module.reason.as_ref());
        lines.push(format!("{:<16} {:<14} {why}", module.name, module.state));
    }
    lines.push(String::new());
    lines.push(format!(
        "{:<16} {:<14} {:<8} WHY",
        "SERVICE", "STATE", "OFFLINE"
    ));
    let chosen = report
        .services
        .iter()
        .filter(|service| service.state != State::NotChosen);
    for service in chosen {
        lines.push(format!(
            "{:<16} {:<14} {:<8} {}",
            service.name,
            service.state,
            offline(service.works_offline),
            explain(service.reason.as_ref())
        ));
    }
    let lines: Vec<&str> = lines.iter().map(|line| line.trim_end()).collect();
    lines.join("\n")
}
