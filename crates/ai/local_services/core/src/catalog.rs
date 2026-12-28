//! The services of a local installation: what each one needs, what it only
//! uses, where it is reached and what it does without a network.
//!
//! `needs` and `uses` were measured, not guessed: every service was stopped in
//! turn on a running stack while the app's own actions were repeated. The
//! results are in `docs/design/roxd-local-install.md`; change both together.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use strum::{Display, EnumIter, EnumString, IntoEnumIterator};

#[cfg(test)]
mod test;

/// A part of the product a person can choose to load.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    Display,
    EnumIter,
    EnumString,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum Module {
    /// Notes. Always loaded.
    Notes,
    /// Tasks.
    Tasks,
    /// Projects and folders.
    Projects,
    /// Uploaded files.
    Files,
    /// Search by name and text.
    Search,
    /// Agent sessions and agents' edits to notes.
    Agent,
    /// The extensions catalog.
    Extensions,
    /// Mail.
    Mail,
    /// Calendar.
    Calendar,
}

/// One service, by the name used in its address and in commands.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    Display,
    EnumIter,
    EnumString,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum ServiceId {
    /// The main database.
    Database,
    /// Short-lived shared state.
    Cache,
    /// Work queues.
    Queues,
    /// The event log between services.
    Events,
    /// Password checks and sign-in records.
    Identity,
    /// Encryption keys for stored credentials.
    Vault,
    /// Stored files.
    ObjectStore,
    /// The search index.
    SearchIndex,
    /// Mailbox on this computer that receives sign-in codes.
    SignInMail,
    /// The gateway that serves every address.
    Gateway,
    /// Sign-in and accounts.
    Accounts,
    /// Notes, tasks, projects, chats, extensions and the search API.
    Documents,
    /// The text of notes, edited together.
    LiveText,
    /// Turns text into the stored note format and back.
    TextFormat,
    /// Live updates to open windows.
    LiveUpdates,
    /// Fills the search index.
    SearchIndexer,
    /// Finishes uploads and checks file links.
    FileIntake,
    /// Pictures and avatars.
    Pictures,
    /// Previews of links and outside pictures.
    Links,
    /// People to suggest.
    People,
    /// Notifications.
    Notifications,
    /// Agent sessions.
    Agent,
    /// Agents' edits to notes.
    AgentEditing,
    /// Mail.
    Mail,
    /// Calendar.
    Calendar,
}

/// What still works without the internet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "level", content = "limit", rename_all = "kebab-case")]
pub enum Offline {
    /// Everything.
    Yes,
    /// Everything except what is named here.
    Partly(&'static str),
    /// Nothing new: what is named here needs the internet.
    No(&'static str),
}

/// What the gateway does with the `Origin` of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginRule {
    /// Passes it on: the service decides itself.
    Service,
    /// Replaces the installation's own origin with this one, for a service with
    /// a fixed list that does not know this installation's address.
    KnownAs(&'static str),
    /// Refuses every other page, for a service that accepts all of them.
    OwnPage,
}

/// Where the gateway sends requests for a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    /// Path prefix on the app's own address.
    pub prefix: &'static str,
    /// Whether the service expects requests without the prefix.
    pub strip: bool,
    /// Host and port inside the installation's network.
    pub upstream: &'static str,
    /// Which pages may send requests.
    pub origin: OriginRule,
}

/// A service another one works without, and what is lost meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Loss {
    /// The service that is down.
    pub service: ServiceId,
    /// What does not work until it is back.
    pub lost: &'static str,
}

/// What is known about a service before it runs.
#[derive(Debug, Clone, Copy)]
pub struct Service {
    /// Containers that make it up, in start order.
    pub containers: &'static [&'static str],
    /// Services it cannot do its work without.
    pub needs: &'static [ServiceId],
    /// Services that have to answer while it starts. Once it runs they may
    /// stop, and it does not come back from a restart until they do.
    pub starts_with: &'static [ServiceId],
    /// Services it works without, with the loss named.
    pub uses: &'static [Loss],
    /// Settings its containers get only in a local installation.
    pub environment: &'static [(&'static str, &'static str)],
    /// Requests it answers. Without any it has no address of its own.
    pub routes: &'static [Route],
    /// What it does without the internet.
    pub offline: Offline,
    /// Whether it keeps data on the disk whose format can change.
    pub keeps_data: bool,
    /// Memory right after the start, rounded up, in MiB.
    pub memory_mib: u16,
}

const fn loss(service: ServiceId, lost: &'static str) -> Loss {
    Loss { service, lost }
}

const fn stripped(prefix: &'static str, upstream: &'static str) -> Route {
    Route {
        prefix,
        strip: true,
        upstream,
        origin: OriginRule::Service,
    }
}

const fn whole(prefix: &'static str, upstream: &'static str) -> Route {
    Route {
        prefix,
        strip: false,
        upstream,
        origin: OriginRule::Service,
    }
}

/// Wrangler asks the internet three things before it serves anything: whether a
/// newer version exists, where this computer is, and whether to send usage
/// data. Behind a network that answers nothing the first one alone holds the
/// start for minutes. The banner's variable is the one that skips it.
const WRANGLER_OFFLINE: &[(&str, &str)] = &[
    ("WRANGLER_HIDE_BANNER", "true"),
    ("CLOUDFLARE_CF_FETCH_ENABLED", "false"),
    ("WRANGLER_SEND_METRICS", "false"),
];

/// Lost in every module: a person who is signed in works on, nobody new does.
const SIGN_IN: Loss = loss(ServiceId::Accounts, "signing in and sending chat messages");

const AGENT_UPSTREAM: &str = "agent_harness_service:8080";

/// A service that others use and nobody opens, to fill in from.
const INNER: Service = Service {
    containers: &[],
    needs: &[],
    starts_with: &[],
    uses: &[],
    environment: &[],
    routes: &[],
    offline: Offline::Yes,
    keeps_data: false,
    memory_mib: 0,
};

impl ServiceId {
    /// Every service.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::iter()
    }

    /// The service's description.
    #[must_use]
    pub const fn service(self) -> Service {
        match self {
            Self::Database => {
                const {
                    Service {
                        containers: &["postgres"],
                        keeps_data: true,
                        memory_mib: 350,
                        ..INNER
                    }
                }
            }
            Self::Cache => {
                const {
                    Service {
                        containers: &["redis"],
                        memory_mib: 220,
                        ..INNER
                    }
                }
            }
            Self::Queues => {
                const {
                    Service {
                        containers: &["localstack"],
                        memory_mib: 440,
                        ..INNER
                    }
                }
            }
            Self::Events => {
                const {
                    Service {
                        containers: &["kafka"],
                        keeps_data: true,
                        memory_mib: 560,
                        ..INNER
                    }
                }
            }
            Self::Identity => {
                const {
                    Service {
                        containers: &["db", "fusionauth"],
                        keeps_data: true,
                        memory_mib: 640,
                        ..INNER
                    }
                }
            }
            Self::Vault => {
                const {
                    Service {
                        containers: &["openbao"],
                        keeps_data: true,
                        memory_mib: 110,
                        ..INNER
                    }
                }
            }
            Self::ObjectStore => {
                const {
                    Service {
                        containers: &["minio"],
                        keeps_data: true,
                        memory_mib: 140,
                        ..INNER
                    }
                }
            }
            Self::SearchIndex => {
                const {
                    Service {
                        containers: &["search"],
                        keeps_data: true,
                        memory_mib: 820,
                        ..INNER
                    }
                }
            }
            Self::SignInMail => {
                const {
                    Service {
                        containers: &["mailpit"],
                        routes: &[Route {
                            origin: OriginRule::OwnPage,
                            ..stripped("/sign-in-mail", "mailpit:8025")
                        }],
                        memory_mib: 20,
                        ..INNER
                    }
                }
            }
            Self::Gateway => {
                const {
                    Service {
                        containers: &[crate::gateway::CONTAINER],
                        memory_mib: 30,
                        ..INNER
                    }
                }
            }
            Self::Accounts => {
                const {
                    Service {
                        containers: &["authentication-service"],
                        needs: &[Self::Database, Self::Cache, Self::Identity],
                        starts_with: &[Self::Queues, Self::SignInMail],
                        uses: &[loss(Self::SignInMail, "sending a sign-in code")],
                        routes: &[stripped("/auth", "authentication-service:8080")],
                        offline: Offline::Partly("sign-in through another company's account"),
                        memory_mib: 130,
                        ..INNER
                    }
                }
            }
            Self::Documents => {
                const {
                    Service {
                        containers: &["document_storage_service"],
                        needs: &[Self::Database],
                        starts_with: &[
                            Self::Cache,
                            Self::Queues,
                            Self::Events,
                            Self::SearchIndex,
                            Self::Accounts,
                        ],
                        uses: &[
                            SIGN_IN,
                            loss(Self::TextFormat, "creating notes and tasks"),
                            loss(Self::LiveText, "opening and editing the text of notes"),
                            loss(Self::LiveUpdates, "sending chat messages"),
                            loss(Self::SearchIndex, "search"),
                            loss(Self::AgentEditing, "reading a note as Markdown"),
                        ],
                        routes: &[stripped("/dss", "document_storage_service:8080")],
                        memory_mib: 290,
                        ..INNER
                    }
                }
            }
            Self::LiveText => {
                const {
                    Service {
                        containers: &["sync_service"],
                        environment: WRANGLER_OFFLINE,
                        routes: &[Route {
                            origin: OriginRule::KnownAs("http://localhost:3000"),
                            ..stripped("/sync", "sync-service:8787")
                        }],
                        keeps_data: true,
                        memory_mib: 460,
                        ..INNER
                    }
                }
            }
            Self::TextFormat => {
                const {
                    Service {
                        containers: &["lexical_service"],
                        routes: &[stripped("/lexical", "lexical-service:8096")],
                        memory_mib: 50,
                        ..INNER
                    }
                }
            }
            Self::LiveUpdates => {
                const {
                    Service {
                        containers: &["connection_gateway"],
                        needs: &[Self::Cache],
                        starts_with: &[Self::Queues],
                        routes: &[stripped("/connection-gateway", "connection_gateway:8080")],
                        memory_mib: 20,
                        ..INNER
                    }
                }
            }
            Self::SearchIndexer => {
                const {
                    Service {
                        containers: &["search_processing_service"],
                        needs: &[
                            Self::SearchIndex,
                            Self::Events,
                            Self::Database,
                            Self::LiveText,
                            Self::TextFormat,
                        ],
                        memory_mib: 30,
                        ..INNER
                    }
                }
            }
            Self::FileIntake => {
                const {
                    Service {
                        containers: &[
                            "storage_events",
                            "storage_gate",
                            "document_upload_finalizer",
                        ],
                        needs: &[Self::ObjectStore, Self::Documents],
                        starts_with: &[Self::Queues],
                        memory_mib: 60,
                        ..INNER
                    }
                }
            }
            Self::Pictures => {
                const {
                    Service {
                        containers: &["static_file_service", "static_file_cdn"],
                        needs: &[Self::ObjectStore],
                        starts_with: &[Self::Queues],
                        routes: &[stripped("/static-file", "static-file-service:8080")],
                        memory_mib: 30,
                        ..INNER
                    }
                }
            }
            Self::Links => {
                const {
                    Service {
                        containers: &["unfurl_service", "image_proxy_service"],
                        routes: &[
                            stripped("/unfurl", "unfurl_service:8080"),
                            stripped("/image-proxy", "image_proxy_service:8080"),
                        ],
                        offline: Offline::No("previews of links and outside pictures"),
                        memory_mib: 30,
                        ..INNER
                    }
                }
            }
            Self::People => {
                const {
                    Service {
                        containers: &["contacts_service"],
                        needs: &[Self::Database],
                        starts_with: &[Self::Queues],
                        routes: &[stripped("/contacts", "contacts_service:8080")],
                        memory_mib: 30,
                        ..INNER
                    }
                }
            }
            Self::Notifications => {
                const {
                    Service {
                        containers: &["notification_service"],
                        needs: &[Self::Database],
                        starts_with: &[Self::Queues, Self::Events, Self::Cache],
                        uses: &[loss(Self::LiveUpdates, "showing a notification at once")],
                        routes: &[stripped("/notification", "notification_service:8080")],
                        offline: Offline::Partly("notifications on the phone"),
                        memory_mib: 40,
                        ..INNER
                    }
                }
            }
            Self::Agent => {
                const {
                    Service {
                        containers: &["agent_harness_service"],
                        needs: &[
                            Self::Documents,
                            Self::LiveUpdates,
                            Self::TextFormat,
                            Self::Events,
                        ],
                        starts_with: &[Self::Queues, Self::Vault],
                        uses: &[
                            loss(Self::AgentEditing, "agents' edits to notes"),
                            loss(Self::Vault, "saved access to other programs"),
                        ],
                        routes: &[
                            stripped("/agent-harness", AGENT_UPSTREAM),
                            whole("/preview", AGENT_UPSTREAM),
                            whole("/scheduled-action", AGENT_UPSTREAM),
                            whole("/cognition", AGENT_UPSTREAM),
                            whole("/mcp", AGENT_UPSTREAM),
                        ],
                        offline: Offline::Partly("answers from a model that runs in the cloud"),
                        memory_mib: 210,
                        ..INNER
                    }
                }
            }
            Self::AgentEditing => {
                const {
                    Service {
                        containers: &["ai_editing_worker"],
                        environment: WRANGLER_OFFLINE,
                        needs: &[Self::LiveText],
                        routes: &[stripped("/ai-editing", "ai-editing-worker:8933")],
                        offline: Offline::Partly("edits by a model that runs in the cloud"),
                        memory_mib: 960,
                        ..INNER
                    }
                }
            }
            Self::Mail => {
                const {
                    Service {
                        containers: &["email_service", "email_pubsub_workers"],
                        needs: &[Self::Database],
                        starts_with: &[Self::Cache, Self::Queues, Self::Events, Self::Vault],
                        routes: &[stripped("/email", "email_service:8080")],
                        offline: Offline::No("sending and receiving mail"),
                        memory_mib: 110,
                        ..INNER
                    }
                }
            }
            Self::Calendar => {
                const {
                    Service {
                        containers: &["calendar_service"],
                        needs: &[Self::Database],
                        starts_with: &[Self::Cache, Self::Queues, Self::Events, Self::Vault],
                        routes: &[stripped("/calendar", "calendar_service:8080")],
                        offline: Offline::Partly("exchange with outside calendars"),
                        memory_mib: 50,
                        ..INNER
                    }
                }
            }
        }
    }

    /// Whether this service stops working when `other` does.
    #[must_use]
    pub fn depends_on(self, other: Self) -> bool {
        let needs = self.service().needs;
        needs.contains(&other) || needs.iter().any(|need| need.depends_on(other))
    }
}

/// `services` and everything they need to work or to start, each after those.
#[must_use]
pub fn in_start_order(services: &BTreeSet<ServiceId>) -> Vec<ServiceId> {
    fn visit(service: ServiceId, seen: &mut BTreeSet<ServiceId>, order: &mut Vec<ServiceId>) {
        if !seen.insert(service) {
            return;
        }
        let Service {
            needs, starts_with, ..
        } = service.service();
        for &need in needs.iter().chain(starts_with) {
            visit(need, seen, order);
        }
        order.push(service);
    }
    let mut seen = BTreeSet::new();
    let mut order = Vec::new();
    for &service in services {
        visit(service, &mut seen, &mut order);
    }
    order
}

/// `services`, given in start order, as groups that can start together: every
/// service comes in a later group than the ones it waits for.
#[must_use]
pub fn start_waves(services: &[ServiceId]) -> Vec<Vec<ServiceId>> {
    let mut depths: BTreeMap<ServiceId, usize> = BTreeMap::new();
    let mut waves: Vec<Vec<ServiceId>> = Vec::new();
    for &service in services {
        let Service {
            needs, starts_with, ..
        } = service.service();
        let waited = needs.iter().chain(starts_with);
        let depth = waited
            .filter_map(|need| depths.get(need))
            .max()
            .map_or(0, |deepest| deepest + 1);
        depths.insert(service, depth);
        match waves.get_mut(depth) {
            Some(wave) => wave.push(service),
            None => waves.push(vec![service]),
        }
    }
    waves
}

impl Module {
    /// Every module.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::iter()
    }

    /// The services the module does not work without. What those need in turn
    /// comes with them.
    #[must_use]
    pub const fn needs(self) -> &'static [ServiceId] {
        match self {
            Self::Notes => &[
                ServiceId::Gateway,
                ServiceId::Documents,
                ServiceId::LiveText,
                ServiceId::TextFormat,
            ],
            Self::Tasks => &[
                ServiceId::Gateway,
                ServiceId::Documents,
                ServiceId::TextFormat,
            ],
            Self::Projects | Self::Extensions => &[ServiceId::Gateway, ServiceId::Documents],
            Self::Files => &[ServiceId::Gateway, ServiceId::FileIntake],
            Self::Search => &[
                ServiceId::Gateway,
                ServiceId::Documents,
                ServiceId::SearchIndex,
            ],
            Self::Agent => &[ServiceId::Gateway, ServiceId::Agent],
            Self::Mail => &[ServiceId::Gateway, ServiceId::Mail],
            Self::Calendar => &[ServiceId::Gateway, ServiceId::Calendar],
        }
    }

    /// Services loaded with the module that it works without.
    #[must_use]
    pub const fn uses(self) -> &'static [Loss] {
        match self {
            Self::Notes => {
                const {
                    &[
                        SIGN_IN,
                        loss(ServiceId::LiveUpdates, "chats and updates without a reload"),
                        loss(ServiceId::Links, "previews of links"),
                    ]
                }
            }
            Self::Files => const { &[SIGN_IN, loss(ServiceId::Pictures, "avatars and pictures")] },
            Self::Agent => {
                const {
                    &[
                        SIGN_IN,
                        loss(ServiceId::AgentEditing, "agents' edits to notes"),
                        loss(ServiceId::Notifications, "notices from agents"),
                    ]
                }
            }
            Self::Mail | Self::Calendar => {
                const { &[SIGN_IN, loss(ServiceId::People, "suggestions of people")] }
            }
            Self::Tasks => {
                const { &[SIGN_IN, loss(ServiceId::LiveText, "the text inside a task")] }
            }
            Self::Search => {
                const {
                    &[
                        SIGN_IN,
                        loss(ServiceId::SearchIndexer, "finding what was just added"),
                    ]
                }
            }
            Self::Projects | Self::Extensions => &[SIGN_IN],
        }
    }

    /// What the module does without the internet: what the most limited of the
    /// services it needs does.
    #[must_use]
    pub fn offline(self) -> Offline {
        let offline = |service: &ServiceId| service.service().offline;
        let rank = |offline: &Offline| match offline {
            Offline::Yes => 0,
            Offline::Partly(_) => 1,
            Offline::No(_) => 2,
        };
        let needs = self.needs().iter().map(offline);
        needs.max_by_key(rank).unwrap_or(Offline::Yes)
    }

    /// Every service the module loads, without what those need in turn.
    pub fn services(self) -> impl Iterator<Item = ServiceId> {
        let used = self.uses().iter().map(|loss| loss.service);
        self.needs().iter().copied().chain(used)
    }
}
