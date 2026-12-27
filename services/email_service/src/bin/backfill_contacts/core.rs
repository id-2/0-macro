mod target;
#[cfg(test)]
mod test;

use std::future::Future;

use contacts_core::models::list::InboxSource;
use contacts_core::models::messages::ContactConnection;
use rootcause::Report;
use rox_env::Environment;
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Serialize, Serializer};
use uuid::Uuid;

pub(crate) use target::{
    ConfigError, SslMode, TargetRefusal, ValidatedContactsQueue, ValidatedLocalAwsEndpoint,
    ValidatedPostgresTarget, ValidatedPosthogConfig, parse_postgres_url, resolve_contacts_queue,
    resolve_local_aws_endpoint, resolve_rox_ids, validate_ambient_environment,
    validate_posthog_config, validate_process_overrides,
};
#[cfg(test)]
pub(crate) use target::{same_environment, validate_contacts_queue};

/// Execution mode for the contacts backfill CLI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mode {
    DryRun,
    Execute,
}

/// Process-level outcome mapped exhaustively to an exit status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Success,
    PartialFailure,
    OperationalFailure,
    Refused,
}

/// Email link metadata required to fetch and publish a user's sent contacts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BackfillLink {
    pub(crate) id: Uuid,
    pub(crate) owner: RoxUserIdStr<'static>,
    /// The contacts list the inbox fills; `None` for a first-party Rox
    /// mailbox, which only records contact connections.
    pub(crate) inbox_source: Option<InboxSource>,
}

/// Outbound port for reading email links and sent-message contact emails.
pub(crate) trait ContactsBackfillStore: Send + Sync {
    fn fetch_link(
        &self,
        rox_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Option<BackfillLink>, Report>> + Send;

    fn fetch_contact_emails(
        &self,
        link_id: Uuid,
    ) -> impl Future<Output = Result<Vec<String>, Report>> + Send;
}

/// Outbound port for publishing contact connections and inbox contacts.
pub(crate) trait ContactsBackfillPublisher: Send + Sync {
    fn enqueue_contact_connections(
        &self,
        connections: Vec<ContactConnection>,
    ) -> impl Future<Output = Result<(), Report>> + Send;

    fn record_inbox_contacts(
        &self,
        inbox: InboxSource,
        contacts: Vec<RoxUserIdStr<'static>>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
}

/// Execution strategy: dry-run has no publisher handle by construction.
pub(crate) enum BackfillExecution<'a, P> {
    DryRun,
    Execute(&'a P),
}

impl<P> BackfillExecution<'_, P> {
    pub(crate) fn mode(&self) -> Mode {
        match self {
            Self::DryRun => Mode::DryRun,
            Self::Execute(_) => Mode::Execute,
        }
    }
}

/// Uninhabited publisher type used when running in dry-run mode.
pub(crate) enum NoPublisher {}

impl ContactsBackfillPublisher for NoPublisher {
    async fn enqueue_contact_connections(
        &self,
        _connections: Vec<ContactConnection>,
    ) -> Result<(), Report> {
        match *self {}
    }

    async fn record_inbox_contacts(
        &self,
        _inbox: InboxSource,
        _contacts: Vec<RoxUserIdStr<'static>>,
    ) -> Result<(), Report> {
        match *self {}
    }
}

/// Per-ID outcome recorded in the backfill report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum BackfillItemStatus {
    DryRunReady,
    Published,
    NoContacts,
    MissingLink,
    Failed,
}

/// Result for a single requested macro user ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct RoxIdResult {
    pub(crate) rox_id: RoxUserIdStr<'static>,
    pub(crate) link_id: Option<Uuid>,
    pub(crate) status: BackfillItemStatus,
    pub(crate) contacts_discovered: usize,
    pub(crate) contacts_published: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

/// Sanitized progress event emitted to diagnostics (never carries email addresses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BackfillProgress {
    pub(crate) index: usize,
    pub(crate) total: usize,
    pub(crate) link_id: Option<Uuid>,
    pub(crate) status: BackfillItemStatus,
    pub(crate) contacts_discovered: usize,
    pub(crate) contacts_published: usize,
}

/// Metadata identifying the backfill target included in the report.
#[derive(Clone, Debug)]
pub(crate) struct BackfillRequest {
    pub(crate) environment: Environment,
    pub(crate) database: String,
    pub(crate) contacts_queue: String,
}

/// Structured report written to stdout (human text or single-line JSON).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BackfillReport {
    #[serde(serialize_with = "serialize_environment")]
    pub(crate) environment: Environment,
    pub(crate) mode: Mode,
    pub(crate) database: String,
    pub(crate) contacts_queue: String,
    pub(crate) total_requested: usize,
    pub(crate) succeeded: usize,
    pub(crate) missing_links: usize,
    pub(crate) failed: usize,
    pub(crate) contacts_discovered: usize,
    pub(crate) contacts_published: usize,
    pub(crate) results: Vec<RoxIdResult>,
}

impl BackfillReport {
    pub(crate) fn outcome(&self) -> Outcome {
        if self.failed > 0 || self.missing_links > 0 {
            Outcome::PartialFailure
        } else {
            Outcome::Success
        }
    }
}

fn serialize_environment<S: Serializer>(
    environment: &Environment,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&environment.to_string())
}

/// Run the contacts backfill use case across all requested macro IDs.
///
/// Missing links and per-ID store/publish errors are recorded without panicking
/// so every requested macro ID is evaluated.
pub(crate) async fn run_backfill<S, P>(
    store: &S,
    execution: BackfillExecution<'_, P>,
    request: BackfillRequest,
    rox_ids: &[RoxUserIdStr<'static>],
    mut on_progress: impl FnMut(BackfillProgress),
) -> BackfillReport
where
    S: ContactsBackfillStore,
    P: ContactsBackfillPublisher,
{
    let mode = execution.mode();
    let total = rox_ids.len();
    let mut results = Vec::with_capacity(total);
    let mut succeeded = 0usize;
    let mut missing_links = 0usize;
    let mut failed = 0usize;
    let mut contacts_discovered = 0usize;
    let mut contacts_published = 0usize;

    for (idx, rox_id) in rox_ids.iter().enumerate() {
        let item = process_one(store, &execution, rox_id).await;

        match item.status {
            BackfillItemStatus::DryRunReady
            | BackfillItemStatus::Published
            | BackfillItemStatus::NoContacts => {
                succeeded += 1;
            }
            BackfillItemStatus::MissingLink => {
                missing_links += 1;
            }
            BackfillItemStatus::Failed => {
                failed += 1;
            }
        }

        contacts_discovered += item.contacts_discovered;
        contacts_published += item.contacts_published;

        on_progress(BackfillProgress {
            index: idx + 1,
            total,
            link_id: item.link_id,
            status: item.status,
            contacts_discovered: item.contacts_discovered,
            contacts_published: item.contacts_published,
        });

        results.push(item);
    }

    BackfillReport {
        environment: request.environment,
        mode,
        database: request.database,
        contacts_queue: request.contacts_queue,
        total_requested: total,
        succeeded,
        missing_links,
        failed,
        contacts_discovered,
        contacts_published,
        results,
    }
}

async fn process_one<S, P>(
    store: &S,
    execution: &BackfillExecution<'_, P>,
    rox_id: &RoxUserIdStr<'static>,
) -> RoxIdResult
where
    S: ContactsBackfillStore,
    P: ContactsBackfillPublisher,
{
    let link = match store.fetch_link(rox_id).await {
        Ok(Some(link)) => link,
        Ok(None) => {
            return RoxIdResult {
                rox_id: rox_id.clone(),
                link_id: None,
                status: BackfillItemStatus::MissingLink,
                contacts_discovered: 0,
                contacts_published: 0,
                error: Some("no email link found".to_owned()),
            };
        }
        Err(error) => {
            return RoxIdResult {
                rox_id: rox_id.clone(),
                link_id: None,
                status: BackfillItemStatus::Failed,
                contacts_discovered: 0,
                contacts_published: 0,
                error: Some(error.to_string()),
            };
        }
    };

    let contact_emails = match store.fetch_contact_emails(link.id).await {
        Ok(emails) => emails,
        Err(error) => {
            return RoxIdResult {
                rox_id: rox_id.clone(),
                link_id: Some(link.id),
                status: BackfillItemStatus::Failed,
                contacts_discovered: 0,
                contacts_published: 0,
                error: Some(error.to_string()),
            };
        }
    };

    if contact_emails.is_empty() {
        return RoxIdResult {
            rox_id: rox_id.clone(),
            link_id: Some(link.id),
            status: BackfillItemStatus::NoContacts,
            contacts_discovered: 0,
            contacts_published: 0,
            error: None,
        };
    }

    let contacts = match contact_emails
        .iter()
        .map(|email| RoxUserIdStr::try_from_email(email))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(contacts) => contacts,
        Err(_) => {
            return RoxIdResult {
                rox_id: rox_id.clone(),
                link_id: Some(link.id),
                status: BackfillItemStatus::Failed,
                contacts_discovered: 0,
                contacts_published: 0,
                error: Some("contact email could not be parsed as a Macro user ID".to_owned()),
            };
        }
    };

    let discovered = contacts.len();

    match execution {
        BackfillExecution::DryRun => RoxIdResult {
            rox_id: rox_id.clone(),
            link_id: Some(link.id),
            status: BackfillItemStatus::DryRunReady,
            contacts_discovered: discovered,
            contacts_published: 0,
            error: None,
        },
        BackfillExecution::Execute(publisher) => {
            let connections = contacts
                .iter()
                .map(|contact| ContactConnection::new(link.owner.clone(), contact.clone()))
                .collect();

            if let Err(error) = publisher.enqueue_contact_connections(connections).await {
                return RoxIdResult {
                    rox_id: rox_id.clone(),
                    link_id: Some(link.id),
                    status: BackfillItemStatus::Failed,
                    contacts_discovered: discovered,
                    contacts_published: 0,
                    error: Some(error.to_string()),
                };
            }

            if let Some(inbox_source) = link.inbox_source
                && let Err(error) = publisher
                    .record_inbox_contacts(inbox_source, contacts)
                    .await
            {
                return RoxIdResult {
                    rox_id: rox_id.clone(),
                    link_id: Some(link.id),
                    status: BackfillItemStatus::Failed,
                    contacts_discovered: discovered,
                    contacts_published: 0,
                    error: Some(error.to_string()),
                };
            }

            RoxIdResult {
                rox_id: rox_id.clone(),
                link_id: Some(link.id),
                status: BackfillItemStatus::Published,
                contacts_discovered: discovered,
                contacts_published: discovered,
                error: None,
            }
        }
    }
}
