//! Composition root of the extension platform: one [`Platform`] over the host's Postgres pool connects every port.
//!
//! | Port (owner) | Implemented by |
//! |---|---|
//! | `domain::ports::{LifecycleStore, PackageDataStore}` (P3) | [`PgLifecycleStore`] |
//! | `domain::ports::{PermissionBroker<PgTx>, AuditSink<PgTx>}` (P3) | [`PgAuthority`] |
//! | `domain::ports::{Catalog, ReleaseHost}` (P3) | [`BuiltinCatalog`], [`BuiltinHost`] |
//! | `authority::ports::{EffectiveInstalls, ProfileAccess, PlanReader}` (P4) | [`PgLifecycleStore`] |
//! | `authority::ports::ListenerRegistry` (P4) | [`BuiltinHost`] |
//! | `authority::ports::{AuthorityStore, AuthorityAudit}` (P4) | [`PgAuthority`] |
//! | `authority::ports::{AdapterAvailability, InFlightCalls, CallerRights}` (P4, root) | [`EnforcedAdapters`], [`NoInFlightCalls`], the caller's choice ([`NoCallerRights`] refuses) |
//! | `http::ports::{ExtensionLifecycle, ExtensionAuthority}` (P9) | [`http::HttpLifecycle`], [`http::HttpAuthority`] |
//! | `agent_tools::ports::{ExtensionManagement, HostToolDecision}` (P8) | [`agent::AgentManagement`], [`tool_gate::ToolGate`] |
//!
//! v0.1 builds carry no server module of any package yet (`crates/extension_packages` does not exist), so
//! [`BuiltinHost`] activates nothing and registers no listener, and package tool calls refuse with
//! `handler_missing`. The catalog is the list of [`ReleaseFacts`] the build passes in.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use extension_manifest::BotTemplate;
use rox_authorization_inbound::RoxAuthorizationState;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;

use crate::domain::authority::capability::{Capability, CapabilityStatus, Target};
use crate::domain::authority::consent::{ConsentPorts, ConsentService};
use crate::domain::authority::decide::Broker;
use crate::domain::authority::ids::{InstallId as AuthorityInstallId, LeaseId};
use crate::domain::authority::lease::{LeasePorts, LeaseService};
use crate::domain::authority::model::AuthorityError;
use crate::domain::authority::model_call::{InFlightRegistry, ModelBackend, ModelMediator};
use crate::domain::authority::ports::{
    AdapterAvailability, CallerRights, ExecutorAnswer, ExecutorChannel, InFlightCalls,
    ListenerRegistry, Observation, ResourceObserver,
};
use crate::domain::bot_template::BotTemplateInstaller;
use crate::domain::models::{ErrorCode, InstallId, PackageId, ReleaseFacts, Settings, Version};
use crate::domain::ports::{Activation, Catalog, Clock, PortError, ReleaseHost, SystemClock};
use crate::domain::service::ExtensionLifecycle;
use crate::domain::slot_holders::SlotClaim;
use crate::inbound::agent_tools::ports::{
    DeclaredAgentTools, ExtensionManagement, HostToolDecision,
};
use crate::inbound::http::router::ExtensionRouterState;
use crate::outbound::authority_pg::PgAuthority;
use crate::outbound::postgres::PgLifecycleStore;

pub mod agent;
pub mod agent_context;
pub mod catalog_loader;
pub mod dispatch;
pub mod executor_gateway;
pub mod http;
pub mod maintenance;
pub mod test_bundle;
pub mod tool_gate;

pub use catalog_loader::{CatalogLoadError, CatalogLoadOptions};

#[cfg(test)]
mod test;

/// A shared clock handle so the lifecycle, consent service, broker and mediator read the same clock.
#[derive(Clone)]
pub struct SharedClock(pub Arc<dyn Clock>);

impl Clock for SharedClock {
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.0.now()
    }
}

/// The lifecycle service as the platform composes it.
pub type PgLifecycle = ExtensionLifecycle<
    PgLifecycleStore,
    BuiltinCatalog,
    PgAuthority,
    PgAuthority,
    BuiltinHost,
    SharedClock,
>;

/// One release in the build, current or previous (lead decision 2: at most two per package).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundledRelease {
    /// Release facts from the verified manifest.
    pub facts: ReleaseFacts,
    /// Whether install and update pin this release.
    pub current: bool,
}

/// Package-level metadata loaded from a verified catalog index.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackageCatalogMeta {
    /// Publisher identifier from the verified index.
    pub publisher_id: String,
    /// Categories from the verified package card.
    pub categories: Vec<String>,
    /// Lowercase searchable text (`id`, localized names/summaries, and upstream slug tokens).
    pub search_text: String,
    /// Declared capability names per release version (for display and policy checks).
    pub declared_permissions: BTreeMap<Version, Vec<String>>,
    /// Direct dependency package ids per release version.
    pub dependencies: BTreeMap<Version, Vec<String>>,
    /// `panel` contributions with `placement: rail` per release version, from its manifest.
    /// A version without an entry counts 0.
    pub rail_panels: BTreeMap<Version, u32>,
    /// Exclusive places each release version claims, from its manifest.
    pub slot_claims: BTreeMap<Version, Vec<SlotClaim>>,
    /// Skills, instructions and MCP servers each release version gives the agent, from its manifest.
    pub agent_context: BTreeMap<Version, agent_context::AgentContextDecl>,
    /// The bot template of each release version that is one.
    pub bot_templates: BTreeMap<Version, BotTemplate>,
    /// Declared `agentTool` entries of each release version, from its manifest.
    pub tool_entries: BTreeMap<Version, Vec<dispatch::ToolEntry>>,
}

/// The releases this build carries, with the verified index sequence they came from.
#[derive(Debug, Clone, Default)]
pub struct BuiltinCatalog {
    sequence: u64,
    releases: Arc<Vec<BundledRelease>>,
    metadata: Arc<BTreeMap<PackageId, PackageCatalogMeta>>,
    test_bundle: Option<Arc<test_bundle::TestBundle>>,
}

impl BuiltinCatalog {
    /// A catalog of `releases` at index `sequence`.
    #[must_use]
    pub fn new(sequence: u64, releases: Vec<BundledRelease>) -> Self {
        Self {
            sequence,
            releases: Arc::new(releases),
            metadata: Arc::new(BTreeMap::new()),
            test_bundle: None,
        }
    }

    /// A catalog of `releases` with verified package-level `metadata` at index `sequence`.
    #[must_use]
    pub fn with_metadata(
        sequence: u64,
        releases: Vec<BundledRelease>,
        metadata: BTreeMap<PackageId, PackageCatalogMeta>,
    ) -> Self {
        Self {
            sequence,
            releases: Arc::new(releases),
            metadata: Arc::new(metadata),
            test_bundle: None,
        }
    }

    /// The web code of `package_id` at `version`, when it is the test bundle of a test-signed
    /// catalog. Every other package runs code built into the app.
    #[must_use]
    pub fn test_bundle_of(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Option<&test_bundle::TestBundle> {
        self.test_bundle
            .as_deref()
            .filter(|bundle| bundle.package_id == *package_id && bundle.version == *version)
    }

    /// Number of current (top-level) packages in this catalog.
    #[must_use]
    pub fn package_count(&self) -> usize {
        self.releases
            .iter()
            .filter(|release| release.current)
            .count()
    }

    /// Verified card categories of a package, or empty when constructed without metadata.
    #[must_use]
    pub fn categories_of(&self, package_id: &PackageId) -> &[String] {
        self.metadata
            .get(package_id)
            .map_or(&[], |meta| meta.categories.as_slice())
    }

    /// Publisher identifier of a package, falling back to the prefix before `.`.
    #[must_use]
    pub fn publisher_of<'a>(&'a self, package_id: &'a PackageId) -> &'a str {
        self.metadata
            .get(package_id)
            .map(|meta| meta.publisher_id.as_str())
            .filter(|publisher| !publisher.is_empty())
            .unwrap_or_else(|| package_id.as_str().split('.').next().unwrap_or_default())
    }

    /// Whether `package_id` matches a search substring (package id, localized card text, or upstream slug).
    #[must_use]
    pub fn matches_query(&self, package_id: &PackageId, query: &str) -> bool {
        let needle = query.to_lowercase();
        if package_id.as_str().contains(needle.as_str()) {
            return true;
        }
        self.metadata
            .get(package_id)
            .is_some_and(|meta| meta.search_text.contains(needle.as_str()))
    }

    /// Declared capability names of `(package_id, version)` from the verified index.
    #[must_use]
    pub fn declared_permissions_of(&self, package_id: &PackageId, version: &Version) -> &[String] {
        self.metadata
            .get(package_id)
            .and_then(|meta| meta.declared_permissions.get(version))
            .map_or(&[], Vec::as_slice)
    }

    /// Direct dependency package ids of `(package_id, version)` from the verified index.
    #[must_use]
    pub fn dependencies_of(&self, package_id: &PackageId, version: &Version) -> &[String] {
        self.metadata
            .get(package_id)
            .and_then(|meta| meta.dependencies.get(version))
            .map_or(&[], Vec::as_slice)
    }

    /// Rail panels `(package_id, version)` declares in its manifest, or 0 when unknown.
    #[must_use]
    pub fn rail_panels_of(&self, package_id: &PackageId, version: &Version) -> u32 {
        self.metadata
            .get(package_id)
            .and_then(|meta| meta.rail_panels.get(version))
            .copied()
            .unwrap_or(0)
    }

    /// Exclusive places `(package_id, version)` claims, or none when unknown.
    #[must_use]
    pub fn slot_claims_of(&self, package_id: &PackageId, version: &Version) -> &[SlotClaim] {
        self.metadata
            .get(package_id)
            .and_then(|meta| meta.slot_claims.get(version))
            .map_or(&[], Vec::as_slice)
    }

    /// The agent context `(package_id, version)` declares in its manifest, if known.
    #[must_use]
    pub fn agent_context_of(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Option<&agent_context::AgentContextDecl> {
        self.metadata
            .get(package_id)
            .and_then(|meta| meta.agent_context.get(version))
    }

    /// The bot template `(package_id, version)` carries, if it is one.
    #[must_use]
    pub fn bot_template_of(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Option<&BotTemplate> {
        self.metadata
            .get(package_id)
            .and_then(|meta| meta.bot_templates.get(version))
    }

    /// Agent tool declarations of a release, distinguishing unknown metadata from no tools.
    #[must_use]
    fn known_tool_entries_of(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Option<&[dispatch::ToolEntry]> {
        self.metadata
            .get(package_id)
            .and_then(|meta| meta.tool_entries.get(version))
            .map(Vec::as_slice)
    }

    /// Documentation of one release, without registration or grant information.
    #[must_use]
    pub fn agent_tool_declarations_of(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> DeclaredAgentTools {
        DeclaredAgentTools {
            version: version.as_str().to_owned(),
            tools: self
                .known_tool_entries_of(package_id, version)
                .map(|entries| {
                    entries
                        .iter()
                        .map(dispatch::ToolEntry::declaration)
                        .collect()
                }),
        }
    }

    /// Declared `agentTool` entries of `(package_id, version)` from its manifest.
    #[must_use]
    pub fn tool_entries_of(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> &[dispatch::ToolEntry] {
        self.known_tool_entries_of(package_id, version)
            .unwrap_or(&[])
    }

    /// Every `agentTool` entry declared across current releases in this catalog.
    #[must_use]
    pub fn current_tool_entries(&self) -> Vec<dispatch::ToolEntry> {
        self.releases
            .iter()
            .filter(|release| release.current)
            .flat_map(|release| {
                self.tool_entries_of(&release.facts.package_id, &release.facts.version)
                    .iter()
                    .cloned()
            })
            .collect()
    }

    /// Every bundled release.
    #[must_use]
    pub fn releases(&self) -> &[BundledRelease] {
        &self.releases
    }

    /// The current release of a package.
    #[must_use]
    pub fn current_of(&self, package_id: &PackageId) -> Option<&ReleaseFacts> {
        self.releases
            .iter()
            .find(|release| release.current && release.facts.package_id == *package_id)
            .map(|release| &release.facts)
    }

    /// Releases of a package in this build, current first.
    #[must_use]
    pub fn releases_of(&self, package_id: &PackageId) -> Vec<&ReleaseFacts> {
        let mut releases: Vec<&BundledRelease> = self
            .releases
            .iter()
            .filter(|release| release.facts.package_id == *package_id)
            .collect();
        releases.sort_by_key(|release| !release.current);
        releases.into_iter().map(|release| &release.facts).collect()
    }

    /// Versions of a package in this build, current first.
    #[must_use]
    pub fn versions_of(&self, package_id: &PackageId) -> Vec<String> {
        self.releases_of(package_id)
            .into_iter()
            .map(|facts| facts.version.as_str().to_owned())
            .collect()
    }
}

impl Catalog for BuiltinCatalog {
    async fn sequence(&self) -> Result<u64, PortError> {
        Ok(self.sequence)
    }

    async fn current(&self, package_id: &PackageId) -> Result<Option<ReleaseFacts>, PortError> {
        Ok(self.current_of(package_id).cloned())
    }

    async fn release(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Result<Option<ReleaseFacts>, PortError> {
        Ok(self
            .releases
            .iter()
            .find(|release| {
                release.facts.package_id == *package_id && release.facts.version == *version
            })
            .map(|release| release.facts.clone()))
    }

    async fn rail_panels(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Result<u32, PortError> {
        Ok(self.rail_panels_of(package_id, version))
    }

    async fn bot_template(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Result<Option<BotTemplate>, PortError> {
        Ok(self.bot_template_of(package_id, version).cloned())
    }
}

/// The server side of the built-in packages. No package ships a server module in v0.1, so activation and the
/// health check pass with nothing to run and no listener is ever registered; deactivation still cancels any
/// in-flight host-mediated calls of the install (C4).
#[derive(Clone, Default)]
pub struct BuiltinHost {
    in_flight: Arc<InFlightRegistry>,
}

impl BuiltinHost {
    /// Host bound to the platform's in-flight call registry.
    #[must_use]
    pub fn with_in_flight(in_flight: Arc<InFlightRegistry>) -> Self {
        Self { in_flight }
    }
}

impl ReleaseHost for BuiltinHost {
    async fn activate(&self, _activation: &Activation) -> Result<(), ErrorCode> {
        Ok(())
    }

    async fn deactivate(&self, install_id: InstallId, _generation: u64) {
        self.in_flight.cancel_install(install_id);
    }

    fn validate_settings(
        &self,
        _release: &ReleaseFacts,
        value: &serde_json::Value,
    ) -> Result<(), ErrorCode> {
        // Without a settings schema in the release facts, only the shape is checked: an object.
        if value.is_object() {
            Ok(())
        } else {
            Err(ErrorCode::InvalidInput)
        }
    }

    fn migrate_settings(
        &self,
        _from: &ReleaseFacts,
        _to: &ReleaseFacts,
        settings: &Settings,
    ) -> Result<serde_json::Value, ErrorCode> {
        Ok(settings.value.clone())
    }
}

#[async_trait]
impl ListenerRegistry for BuiltinHost {
    async fn stop_requiring(
        &self,
        _install: AuthorityInstallId,
        _capabilities: &[Capability],
    ) -> usize {
        0
    }
}

/// v0.1 adapters: a capability has one exactly when the contract marks it enforced.
#[derive(Debug, Clone, Copy, Default)]
pub struct EnforcedAdapters;

impl AdapterAvailability for EnforcedAdapters {
    fn available(&self, capability: Capability) -> bool {
        capability.status() == CapabilityStatus::Enforced
    }
}

/// No host-mediated call runs outside the decision yet; a revocation has nothing to cancel.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoInFlightCalls;

#[async_trait]
impl InFlightCalls for NoInFlightCalls {
    async fn cancel_below(&self, _install: AuthorityInstallId, _epoch: i64) -> usize {
        0
    }
}

/// Refuses every entity target: the composition has no `entity_access` adapter. Fail closed until one exists.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCallerRights;

#[async_trait]
impl CallerRights for NoCallerRights {
    async fn holds(
        &self,
        _user: &RoxUserIdStr<'_>,
        _capability: Capability,
        _target: &Target,
    ) -> Result<bool, AuthorityError> {
        Ok(false)
    }
}

fn lifecycle(
    store: &PgLifecycleStore,
    catalog: &BuiltinCatalog,
    authority: &PgAuthority,
    host: BuiltinHost,
    clock: &Arc<dyn Clock>,
) -> PgLifecycle {
    ExtensionLifecycle::new(
        store.clone(),
        catalog.clone(),
        authority.clone(),
        authority.clone(),
        host,
        SharedClock(Arc::clone(clock)),
    )
}

/// Fail-safe executor channel until the runtime gateway transport is attached: unreachable cleanups stay `cleanup_due`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoExecutorChannel;

#[async_trait]
impl ExecutorChannel for NoExecutorChannel {
    async fn stop(
        &self,
        _machine: harness_id::HarnessId,
        _lease: LeaseId,
        _cleanup: &serde_json::Value,
    ) -> ExecutorAnswer {
        ExecutorAnswer::Unreachable
    }
}

/// Fail-closed resource observer until the runtime gateway observer is attached.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoResourceObserver;

#[async_trait]
impl ResourceObserver for NoResourceObserver {
    async fn observe(
        &self,
        _machine: harness_id::HarnessId,
        _lease: LeaseId,
        _resource_key: &str,
    ) -> Result<Observation, AuthorityError> {
        Err(AuthorityError::HostUnavailable)
    }
}

/// Every port of the platform over one pool.
pub struct Platform {
    pool: PgPool,
    catalog: BuiltinCatalog,
    store: PgLifecycleStore,
    authority: PgAuthority,
    lifecycle: Arc<PgLifecycle>,
    consent: Arc<ConsentService>,
    rights: Arc<dyn CallerRights>,
    in_flight: Arc<InFlightRegistry>,
    executor_channel: Arc<dyn ExecutorChannel>,
    resource_observer: Arc<dyn ResourceObserver>,
    clock: Arc<dyn Clock>,
}

impl Platform {
    /// Compose the platform on the host's pool, with the build's catalog and the caller-rights adapter.
    #[must_use]
    pub fn postgres(pool: PgPool, catalog: BuiltinCatalog, rights: Arc<dyn CallerRights>) -> Self {
        Self::postgres_with_clock(pool, catalog, rights, Arc::new(SystemClock))
    }

    /// Install bot templates through `bots`. Without it every template install is refused.
    #[must_use]
    pub fn with_bot_templates(mut self, bots: Arc<dyn BotTemplateInstaller>) -> Self {
        self.lifecycle = Arc::new(
            lifecycle(
                &self.store,
                &self.catalog,
                &self.authority,
                BuiltinHost::with_in_flight(Arc::clone(&self.in_flight)),
                &self.clock,
            )
            .with_bot_templates(bots),
        );
        self
    }

    /// Compose the platform with an explicit clock (used by tests that advance time across TTL windows).
    #[must_use]
    pub fn postgres_with_clock(
        pool: PgPool,
        catalog: BuiltinCatalog,
        rights: Arc<dyn CallerRights>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let store = PgLifecycleStore::new(pool.clone());
        let authority = PgAuthority::new(pool.clone());
        let in_flight = Arc::new(InFlightRegistry::new());
        let host = BuiltinHost::with_in_flight(Arc::clone(&in_flight));
        let lifecycle = Arc::new(lifecycle(
            &store,
            &catalog,
            &authority,
            host.clone(),
            &clock,
        ));
        let reads = Arc::new(store.clone());
        let consent = Arc::new(ConsentService::new(ConsentPorts {
            plans: reads.clone(),
            profiles: reads.clone(),
            installs: reads,
            store: Arc::new(authority.clone()),
            calls: Arc::clone(&in_flight) as Arc<dyn InFlightCalls>,
            listeners: Arc::new(host),
            audit: Arc::new(authority.clone()),
            clock: Arc::clone(&clock),
        }));
        Self {
            pool,
            catalog,
            store,
            authority,
            lifecycle,
            consent,
            rights,
            in_flight,
            executor_channel: Arc::new(NoExecutorChannel),
            resource_observer: Arc::new(NoResourceObserver),
            clock,
        }
    }

    /// Attach the runtime gateway executor channel and second-path resource observer.
    #[must_use]
    pub fn with_executor(
        mut self,
        channel: Arc<dyn ExecutorChannel>,
        observer: Arc<dyn ResourceObserver>,
    ) -> Self {
        self.executor_channel = channel;
        self.resource_observer = observer;
        self
    }

    /// The pool.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The build's catalog.
    #[must_use]
    pub fn catalog(&self) -> &BuiltinCatalog {
        &self.catalog
    }

    /// The lifecycle service.
    #[must_use]
    pub fn lifecycle(&self) -> &Arc<PgLifecycle> {
        &self.lifecycle
    }

    /// Consent, grant and revocation.
    #[must_use]
    pub fn consent(&self) -> &Arc<ConsentService> {
        &self.consent
    }

    /// The lifecycle store.
    #[must_use]
    pub fn store(&self) -> &PgLifecycleStore {
        &self.store
    }

    /// The authority store.
    #[must_use]
    pub fn authority(&self) -> &PgAuthority {
        &self.authority
    }

    /// The permission broker: the one host decision function for package calls.
    #[must_use]
    pub fn broker(&self) -> Broker {
        Broker::new(
            Arc::new(self.store.clone()),
            Arc::new(self.authority.clone()),
            self.rights.clone(),
            Arc::new(EnforcedAdapters),
            Arc::new(self.authority.clone()),
            Arc::clone(&self.clock),
        )
    }

    /// Registry of in-flight host calls cancelled on revocation and deactivation.
    #[must_use]
    pub fn in_flight(&self) -> &Arc<InFlightRegistry> {
        &self.in_flight
    }

    /// Lease engine over the platform's store, authority, executor gateway, and clock.
    #[must_use]
    pub fn leases(&self) -> LeaseService {
        LeaseService::new(LeasePorts {
            store: Arc::new(self.authority.clone()),
            installs: Arc::new(self.store.clone()),
            executor: Arc::clone(&self.executor_channel),
            observer: Arc::clone(&self.resource_observer),
            audit: Arc::new(self.authority.clone()),
            clock: Arc::clone(&self.clock),
        })
    }

    /// Broker-enforced `model.complete` mediator (C1..C4) over `backend`.
    #[must_use]
    pub fn model_mediator(&self, backend: Arc<dyn ModelBackend>) -> ModelMediator {
        ModelMediator::new(
            Arc::new(self.broker()),
            Arc::new(self.authority.clone()),
            Arc::clone(&self.in_flight),
            backend,
            Arc::clone(&self.clock),
        )
    }

    /// State of the management router (`inbound::http::router::router`).
    #[must_use]
    pub fn router_state<A>(
        self: &Arc<Self>,
        authorization: RoxAuthorizationState<A>,
    ) -> ExtensionRouterState<A> {
        ExtensionRouterState {
            lifecycle: Arc::new(http::HttpLifecycle::new(self.clone())),
            authority: Arc::new(http::HttpAuthority::new(self.clone())),
            authorization,
        }
    }

    /// The management service of the agent tools (`ExtensionToolSet::for_caller`, `ExtensionManagementTools`).
    #[must_use]
    pub fn management(self: &Arc<Self>) -> Arc<dyn ExtensionManagement> {
        Arc::new(agent::AgentManagement::new(self.clone()))
    }

    /// [`Self::management`] whose package tools come from `tools`.
    #[must_use]
    pub fn management_with_tools(
        self: &Arc<Self>,
        tools: Arc<dispatch::ToolDispatcher>,
    ) -> Arc<dyn ExtensionManagement> {
        Arc::new(agent::AgentManagement::new(self.clone()).with_tools(tools))
    }

    /// The host decision function of package tool calls.
    #[must_use]
    pub fn tool_decision(self: &Arc<Self>) -> Arc<dyn HostToolDecision> {
        Arc::new(tool_gate::ToolGate::new(self.clone()))
    }

    /// [`Self::tool_decision`] wired to a dynamic `beforeToolCallAdvisor` source.
    #[must_use]
    pub fn tool_decision_with_advisor_source(
        self: &Arc<Self>,
        source: Arc<dyn tool_gate::AdvisorSource>,
    ) -> Arc<dyn HostToolDecision> {
        Arc::new(tool_gate::ToolGate::new(self.clone()).with_advisor_source(source))
    }
}
