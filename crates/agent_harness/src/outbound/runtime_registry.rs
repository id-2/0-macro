//! The live runtime connections, one per harness that has dialed in, plus
//! session-independent executor lease channel routing.
//!
//! Lease channels are addressed by `(lease_id, generation)` + `harness_id` +
//! `runtime_connection_id`, so executor traffic does not depend on any ACP
//! session and fails closed (`lease_stale`) whenever a runtime disconnects or
//! redials under a new `RuntimeConnectionId`.

use std::sync::Arc;
use std::time::Duration;

use agent_client_protocol::schema::v1::SessionId;

use agent_runtime_protocol::domain::ports::{Transport, TransportReceiver, TransportSender};
use agent_runtime_protocol::domain::schema::executor::{
    ExecutorCapabilities, ExecutorCapability, ExecutorErrorCode, ExecutorRequest,
    ExecutorRequestPayload, LeaseChannelAddress, LeaseKey, MAX_EXECUTOR_MESSAGE_BYTES,
};
use agent_runtime_protocol::domain::schema::v0::{ToRuntimeMessage, ToServerMessage};
use agent_session::domain::connection::{
    ListedSession, RuntimeAttachment, RuntimeConnection, SessionChannel,
};
use agent_session::domain::model::AgentSessionId;
use bot_id::BotId;
use dashmap::DashMap;
use harness_id::HarnessId;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::domain::ports::{
    ConnectionRecorded, HarnessBindings, HarnessPresence, RuntimeConnectionId, RuntimeConnections,
};

#[cfg(test)]
mod test;

/// How long a dialed-in runtime has to list the sessions it still serves.
const LIVE_SESSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// ACP sessions a runtime that just dialed in for `harness` still serves.
#[derive(Debug, Clone)]
pub struct LiveRuntimeSessions {
    /// The harness the runtime dialed in for.
    pub harness: HarnessId,
    /// Its agents' live ACP sessions, with when each last saw activity.
    pub acp_sessions: Vec<ListedSession>,
    /// The span that asked, for reattaching to follow from.
    pub span: tracing::Span,
}

/// The optional messages and executor capabilities a runtime advertised in
/// `x-macro-runtime-accepts` when it dialed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuntimeAccepts {
    /// `ToRuntimeMessage::AgentsChanged`.
    pub agents_changed: bool,
    /// Executor protocol capabilities (`leases` plus domain capability tags).
    pub executor: ExecutorCapabilities,
}

/// Session-independent handle for sending executor requests on one bound lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundLeaseChannel {
    /// Full routing address (`lease_id`, `generation`, `harness_id`, `runtime_connection_id`).
    pub address: LeaseChannelAddress,
    /// Capabilities negotiated on this live connection.
    pub negotiated: ExecutorCapabilities,
}

/// Failure when opening or dispatching on a session-independent executor lease channel.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExecutorChannelError {
    /// No live runtime connection exists for `harness_id`.
    #[error("runtime {0} is not connected")]
    NotConnected(HarnessId),
    /// The runtime did not advertise `leases` and the required capability tag.
    #[error("runtime does not advertise required executor capability")]
    CapabilityUnavailable,
    /// The live connection changed (`runtime_connection_id` mismatch) or lease key is stale.
    #[error("lease channel connection or generation is stale")]
    ChannelStale,
    /// Serialized request exceeds [`MAX_EXECUTOR_MESSAGE_BYTES`].
    #[error("executor message exceeds wire size limit")]
    MessageTooLarge,
    /// Underlying transport send failed.
    #[error("runtime transport closed while sending executor message")]
    TransportClosed,
}

impl ExecutorChannelError {
    /// Map to the closed Contract §6.6 error code.
    #[must_use]
    pub const fn error_code(&self) -> ExecutorErrorCode {
        match self {
            Self::NotConnected(_) | Self::TransportClosed => ExecutorErrorCode::HostUnavailable,
            Self::CapabilityUnavailable => ExecutorErrorCode::ExecutorUnavailable,
            Self::ChannelStale => ExecutorErrorCode::LeaseStale,
            Self::MessageTooLarge => ExecutorErrorCode::InvalidInput,
        }
    }
}

/// A connection and the identity its presence reports and lease channels carry.
struct ListedConnection<Sender> {
    id: RuntimeConnectionId,
    connection: Arc<RuntimeConnection<Sender>>,
    executor_tx: Sender,
    accepts: RuntimeAccepts,
}

struct ReassembledTransport<S, R>(S, R);

impl<S, R> Transport<ToRuntimeMessage, ToServerMessage> for ReassembledTransport<S, R>
where
    S: TransportSender<ToRuntimeMessage>,
    R: TransportReceiver<ToServerMessage>,
{
    type Sender = S;
    type Receiver = R;

    fn split(self) -> (Self::Sender, Self::Receiver) {
        (self.0, self.1)
    }
}

impl<Sender: Clone> Clone for ListedConnection<Sender> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            connection: Arc::clone(&self.connection),
            executor_tx: self.executor_tx.clone(),
            accepts: self.accepts,
        }
    }
}

/// Every harness's live runtime connection and its session-independent lease channels.
pub struct RuntimeRegistry<Sender> {
    connections: DashMap<HarnessId, ListedConnection<Sender>>,
    /// Active lease channels indexed by `(lease_id, generation)` -> `(HarnessId, RuntimeConnectionId)`.
    lease_channels: DashMap<LeaseKey, (HarnessId, RuntimeConnectionId)>,
    presence: Option<Arc<dyn HarnessPresence>>,
    live_sessions: Option<mpsc::UnboundedSender<LiveRuntimeSessions>>,
}

impl<Sender> Default for RuntimeRegistry<Sender> {
    fn default() -> Self {
        Self {
            connections: DashMap::new(),
            lease_channels: DashMap::new(),
            presence: None,
            live_sessions: None,
        }
    }
}

impl<Sender> RuntimeRegistry<Sender>
where
    Sender: TransportSender<ToRuntimeMessage> + Clone,
{
    /// An empty registry.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// An empty registry that reports attach/detach to `presence` and the
    /// sessions each dialed-in runtime still serves to `live_sessions`.
    #[must_use]
    pub fn with_presence(
        presence: Arc<dyn HarnessPresence>,
        live_sessions: mpsc::UnboundedSender<LiveRuntimeSessions>,
    ) -> Arc<Self> {
        Arc::new(Self {
            connections: DashMap::new(),
            lease_channels: DashMap::new(),
            presence: Some(presence),
            live_sessions: Some(live_sessions),
        })
    }

    /// An empty registry that reports the sessions each dialed-in runtime
    /// still serves to `live_sessions`.
    #[must_use]
    pub fn reporting_live_sessions(
        live_sessions: mpsc::UnboundedSender<LiveRuntimeSessions>,
    ) -> Arc<Self> {
        Arc::new(Self {
            live_sessions: Some(live_sessions),
            ..Self::default()
        })
    }

    /// Whether a harness currently has a runtime connected.
    #[must_use]
    pub fn is_connected(&self, harness: HarnessId) -> bool {
        self.connections.contains_key(&harness)
    }

    /// Negotiated executor capabilities for a connected harness, if any.
    #[must_use]
    pub fn executor_capabilities(&self, harness: HarnessId) -> Option<ExecutorCapabilities> {
        self.connections
            .get(&harness)
            .map(|entry| entry.accepts.executor)
    }

    /// Bind a session-independent lease channel to `harness`'s current live
    /// connection after verifying `required_capability` (or base `leases` if `None`).
    pub fn bind_lease_channel(
        &self,
        harness: HarnessId,
        lease_id: impl Into<String>,
        generation: u64,
        required_capability: Option<ExecutorCapability>,
    ) -> Result<BoundLeaseChannel, ExecutorChannelError> {
        let entry = self
            .connections
            .get(&harness)
            .ok_or(ExecutorChannelError::NotConnected(harness))?;

        let supported = match required_capability {
            Some(cap) => entry.accepts.executor.supports(cap),
            None => entry.accepts.executor.leases,
        };
        if !supported {
            return Err(ExecutorChannelError::CapabilityUnavailable);
        }

        let address = LeaseChannelAddress::new(
            lease_id,
            generation,
            harness.to_string(),
            entry.id.to_string(),
        );
        self.lease_channels
            .insert(address.lease_key(), (harness, entry.id));

        Ok(BoundLeaseChannel {
            address,
            negotiated: entry.accepts.executor,
        })
    }

    /// Release a lease channel binding from the in-memory routing table.
    pub fn unbind_lease_channel(&self, key: &LeaseKey) {
        self.lease_channels.remove(key);
    }

    /// Send a session-independent [`ExecutorRequest`] on a bound lease channel.
    ///
    /// Refuses the call before transmitting if:
    /// - the harness disconnected,
    /// - the connection was displaced by a redial (`runtime_connection_id` mismatch),
    /// - the runtime did not advertise `leases` + the payload's capability tag,
    /// - the serialized envelope exceeds [`MAX_EXECUTOR_MESSAGE_BYTES`].
    pub async fn send_executor_request(
        &self,
        harness: HarnessId,
        request: ExecutorRequest,
    ) -> Result<(), ExecutorChannelError> {
        let entry = self
            .connections
            .get(&harness)
            .map(|e| e.clone())
            .ok_or(ExecutorChannelError::NotConnected(harness))?;

        if entry.id.to_string() != request.channel.runtime_connection_id
            || harness.to_string() != request.channel.harness_id
        {
            return Err(ExecutorChannelError::ChannelStale);
        }

        if !entry.accepts.executor.supports_payload(&request.payload) {
            return Err(ExecutorChannelError::CapabilityUnavailable);
        }

        // Enforce wire size cap prior to queuing on the WebSocket.
        let wire_len = serde_json::to_vec(&ToRuntimeMessage::ExecutorRequest(Box::new(
            request.clone(),
        )))
        .map_err(|_| ExecutorChannelError::MessageTooLarge)?
        .len();
        if wire_len > MAX_EXECUTOR_MESSAGE_BYTES {
            return Err(ExecutorChannelError::MessageTooLarge);
        }

        let is_stop = matches!(request.payload, ExecutorRequestPayload::LeaseStop { .. });
        let lease_key = request.channel.lease_key();

        entry
            .executor_tx
            .send(ToRuntimeMessage::ExecutorRequest(Box::new(request)))
            .await
            .map_err(|_| ExecutorChannelError::TransportClosed)?;

        if is_stop {
            self.lease_channels.remove(&lease_key);
        }
        Ok(())
    }

    /// Ask a harness's live runtime to probe a fresh ACP process.
    pub async fn probe_models(
        &self,
        harness: HarnessId,
    ) -> Option<
        Result<
            Vec<agent_client_protocol::schema::v1::SessionConfigOption>,
            agent_session::domain::connection::ModelProbeError,
        >,
    > {
        let connection = self
            .connections
            .get(&harness)
            .map(|entry| Arc::clone(&entry.connection))?;
        Some(connection.probe_models().await)
    }

    /// Take over as `harness`'s connection, displacing whatever it had.
    pub fn attach<Carrier>(self: &Arc<Self>, harness: HarnessId, carrier: Carrier)
    where
        Carrier: Transport<ToRuntimeMessage, ToServerMessage, Sender = Sender>,
    {
        self.attach_accepting(harness, carrier, RuntimeAccepts::default());
    }

    /// [`Self::attach`] a runtime that accepts the optional messages and
    /// executor capabilities in `accepts`.
    pub fn attach_accepting<Carrier>(
        self: &Arc<Self>,
        harness: HarnessId,
        carrier: Carrier,
        accepts: RuntimeAccepts,
    ) where
        Carrier: Transport<ToRuntimeMessage, ToServerMessage, Sender = Sender>,
    {
        let (sender, receiver) = carrier.split();
        let executor_tx = sender.clone();
        let listed = ListedConnection {
            id: RuntimeConnectionId::generate(),
            connection: RuntimeConnection::connect(ReassembledTransport(sender, receiver)),
            executor_tx,
            accepts,
        };

        if let Some(displaced) = self.connections.insert(harness, listed.clone()) {
            displaced.connection.evict();
            // Evict any lease channel bindings pinned to the displaced connection id:
            // leases never silently re-open on reconnect without explicit reconciliation.
            self.evict_connection_leases(displaced.id);
            tracing::info!(
                %harness,
                connection = %listed.id,
                displaced_connection = %displaced.id,
                "a redialed runtime replaced this harness's connection"
            );
        }
        let connected_write = self.presence.as_ref().map(|presence| {
            tokio::spawn(record_connected(
                Arc::clone(presence),
                harness,
                listed.clone(),
            ))
        });
        if let Some(live_sessions) = &self.live_sessions {
            tokio::spawn(report_live_sessions(
                harness,
                Arc::clone(&listed.connection),
                live_sessions.clone(),
            ));
        }
        self.watch_for_close(harness, listed, connected_write);
    }

    /// Drop every lease channel binding associated with a closed or displaced connection.
    fn evict_connection_leases(&self, connection_id: RuntimeConnectionId) {
        self.lease_channels
            .retain(|_, (_, bound_conn)| *bound_conn != connection_id);
    }

    /// Tell presence which connections this process still holds.
    pub async fn renew_presence(&self) {
        let Some(presence) = &self.presence else {
            return;
        };

        let live: Vec<_> = self
            .connections
            .iter()
            .map(|entry| (*entry.key(), entry.id))
            .collect();
        if !live.is_empty() {
            Arc::clone(presence).renew(live).await;
        }
    }

    fn watch_for_close(
        self: &Arc<Self>,
        harness: HarnessId,
        listed: ListedConnection<Sender>,
        connected_write: Option<JoinHandle<()>>,
    ) {
        tokio::spawn(Arc::clone(self).drop_when_closed(harness, listed, connected_write));
    }

    async fn drop_when_closed(
        self: Arc<Self>,
        harness: HarnessId,
        listed: ListedConnection<Sender>,
        connected_write: Option<JoinHandle<()>>,
    ) {
        listed.connection.closed().await;
        self.evict_connection_leases(listed.id);
        let removed = self
            .connections
            .remove_if(&harness, |_, current| current.id == listed.id)
            .is_some();
        if let Some(presence) = &self.presence {
            if let Some(connected_write) = connected_write {
                let _ = connected_write.await;
            }
            Arc::clone(presence).disconnected(harness, listed.id).await;
        }
        if removed {
            tracing::info!(
                %harness,
                connection = %listed.id,
                "dropped this harness's closed runtime connection"
            );
        }
    }
}

async fn record_connected<Sender>(
    presence: Arc<dyn HarnessPresence>,
    harness: HarnessId,
    listed: ListedConnection<Sender>,
) where
    Sender: TransportSender<ToRuntimeMessage>,
{
    let recorded = presence.connected(harness, listed.id).await;
    if recorded != ConnectionRecorded::AgentBound || !listed.accepts.agents_changed {
        return;
    }
    if let Err(error) = listed.connection.agents_changed().await {
        tracing::debug!(%harness, error = %error, "could not tell the runtime its agents changed");
    }
}

#[tracing::instrument(
    name = "agent.runtime.live_sessions",
    skip_all,
    fields(%harness, agent.runtime.live_sessions = tracing::field::Empty)
)]
async fn report_live_sessions<Sender>(
    harness: HarnessId,
    connection: Arc<RuntimeConnection<Sender>>,
    live_sessions: mpsc::UnboundedSender<LiveRuntimeSessions>,
) where
    Sender: TransportSender<ToRuntimeMessage>,
{
    let listed = match tokio::time::timeout(LIVE_SESSIONS_TIMEOUT, connection.list_sessions()).await
    {
        Ok(Ok(listed)) => listed,
        Ok(Err(error)) => {
            tracing::debug!(error = %error, "the runtime listed no live sessions");
            return;
        }
        Err(_) => {
            tracing::warn!("the runtime did not list its live sessions in time");
            return;
        }
    };
    tracing::Span::current().record("agent.runtime.live_sessions", listed.len());
    if listed.is_empty() {
        return;
    }
    let _ = live_sessions.send(LiveRuntimeSessions {
        harness,
        acp_sessions: listed,
        span: tracing::Span::current(),
    });
}

/// [`RuntimeConnections`] over the harness-keyed registry.
pub struct HarnessKeyedConnections<Bindings, Sender> {
    bindings: Bindings,
    registry: Arc<RuntimeRegistry<Sender>>,
}

impl<Bindings, Sender> HarnessKeyedConnections<Bindings, Sender> {
    /// Wrap the registry with a bot-to-harness resolver.
    pub fn new(bindings: Bindings, registry: Arc<RuntimeRegistry<Sender>>) -> Self {
        Self { bindings, registry }
    }
}

impl<Bindings, Sender> RuntimeConnections for HarnessKeyedConnections<Bindings, Sender>
where
    Bindings: HarnessBindings,
    Sender: TransportSender<ToRuntimeMessage> + Clone,
{
    type Connector = SessionChannel<Sender>;

    async fn bind(
        &self,
        bot: BotId,
        session: AgentSessionId,
    ) -> Option<RuntimeAttachment<SessionChannel<Sender>>> {
        let harness = match self.bindings.harness_for(bot).await {
            Ok(Some(harness)) => harness,
            Ok(None) => return None,
            Err(error) => {
                tracing::error!(error = ?error, %bot, "bot-to-harness resolution failed");
                return None;
            }
        };
        let connection = self
            .registry
            .connections
            .get(&harness)
            .map(|entry| Arc::clone(&entry.connection))?;
        Some(connection.bind(session).await)
    }

    async fn bound_harness(&self, bot: BotId) -> anyhow::Result<Option<HarnessId>> {
        self.bindings.harness_for(bot).await
    }

    fn is_connected(&self, harness: HarnessId) -> bool {
        self.registry.is_connected(harness)
    }

    async fn access_facts(
        &self,
        bot: BotId,
        actor: Option<&macro_user_id::user_id::MacroUserIdStr<'static>>,
    ) -> anyhow::Result<Option<crate::domain::model::RuntimeAccessFacts>> {
        self.bindings.access_facts(bot, actor).await
    }

    async fn sessions_on_harness(
        &self,
        harness: HarnessId,
        acp_sessions: &[SessionId],
    ) -> anyhow::Result<crate::domain::model::ListedSessions> {
        self.bindings
            .sessions_on_harness(harness, acp_sessions)
            .await
    }
}
