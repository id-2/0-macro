//! The live runtime connections, one per harness that has dialed in, plus
//! session-independent executor lease channel routing.
//!
//! Held apart from the session model because a connection is liveness: it
//! exists while a socket does, so it is never persisted and never survives a
//! restart. What is durable is each session's `acp_session_id`, which is how a
//! session re-establishes itself on whatever process dials in next.
//!
//! One entry per harness. A harness's runtime dials once and carries every
//! session of every agent bound to it, so this is what makes many ACP sessions
//! - across many bots - share one harness process.
//!
//! Lease channels are addressed by `(lease_id, generation)` + `harness_id` +
//! `runtime_connection_id`, so executor traffic does not depend on any ACP
//! session and fails closed (`lease_stale`) whenever a runtime disconnects or
//! redials under a new `RuntimeConnectionId`.

use std::sync::Arc;
use std::time::Duration;

use agent_client_protocol::RawJsonRpcMessage;
use agent_client_protocol::schema::v1::{InitializeResponse, Response as AcpResponse, SessionId};
use agent_fold_core::model::Harness as FoldHarness;

use agent_runtime_protocol_core::connection::{
    CachedLeaseInventory, ExecutorServerError, ExecutorServerHandler, PendingExecutorHandler,
};
use agent_runtime_protocol_core::credential::PresentedCredential;
use agent_runtime_protocol_core::ports::{
    Transport, TransportError, TransportReceiver, TransportSender,
};
use agent_runtime_protocol_core::schema::executor::{
    ExecutorCapabilities, ExecutorCapability, ExecutorErrorCode, ExecutorEvent, ExecutorRequest,
    ExecutorRequestPayload, ExecutorResponse, LeaseChannelAddress, LeaseKey,
    MAX_EXECUTOR_MESSAGE_BYTES,
};
use agent_runtime_protocol_core::schema::v0::{AcpMessage, ToRuntimeMessage, ToServerMessage};
use agent_session_core::connection::{
    ListedSession, RuntimeAttachment, RuntimeConnection, SessionChannel,
};
use agent_session_core::model::AgentSessionId;
use agent_session_core::session::HandshakeStatus;
use bot_id::BotId;
use dashmap::DashMap;
use harness_id::HarnessId;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tracing::Instrument as _;

pub use crate::ports::RuntimeAccepts;
use crate::ports::{
    ConnectionRecorded, HarnessBindings, HarnessPresence, RuntimeConnectionId, RuntimeConnections,
};
use crate::telemetry::{
    ClientVersion, DisconnectReason, ErrorCategory, HarnessMetrics, HarnessVariant,
    RuntimeDialMetadata, RuntimeRpcOperation, RuntimeRpcOutcome, TransportKind, duration_ms_i64,
};

#[cfg(test)]
mod test;

/// How long a dialed-in runtime has to list the sessions it still serves.
const LIVE_SESSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a session's bind waits for its runtime to present the credential
/// its running agent holds, before provisioning a new one. The runtime asks
/// herdr about one agent; a bind holds the prompt that triggered it.
const SESSION_CREDENTIAL_TIMEOUT: Duration = Duration::from_secs(5);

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
    /// Underlying transport send failed or disconnected before a response arrived.
    #[error("runtime transport closed while sending executor message")]
    TransportClosed,
    /// Request deadline elapsed before a correlated response arrived.
    #[error("timed out waiting for executor response")]
    Timeout,
    /// Another in-flight request already uses the same `request_id`.
    #[error("duplicate in-flight executor request id")]
    DuplicateRequest,
}

impl ExecutorChannelError {
    /// Map to the closed Contract §6.6 error code.
    #[must_use]
    pub const fn error_code(&self) -> ExecutorErrorCode {
        match self {
            Self::NotConnected(_) | Self::TransportClosed | Self::Timeout => {
                ExecutorErrorCode::HostUnavailable
            }
            Self::CapabilityUnavailable => ExecutorErrorCode::ExecutorUnavailable,
            Self::ChannelStale => ExecutorErrorCode::LeaseStale,
            Self::MessageTooLarge | Self::DuplicateRequest => ExecutorErrorCode::InvalidInput,
        }
    }
}

/// A connection and the identity its presence reports and lease channels carry.
struct ListedConnection<Sender> {
    /// Always `connection.id()`.
    id: RuntimeConnectionId,
    connection: Arc<RuntimeConnection<Sender>>,
    executor_tx: Sender,
    metadata: RuntimeDialMetadata,
    connected_at: Instant,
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

/// Intercepts executor responses and events before they reach the ACP session
/// router so session-independent executor traffic never pollutes transcripts.
struct ExecutorInterceptReceiver<R> {
    inner: R,
    handler: Arc<PendingExecutorHandler>,
}

impl<R> TransportReceiver<ToServerMessage> for ExecutorInterceptReceiver<R>
where
    R: TransportReceiver<ToServerMessage>,
{
    async fn recv(&mut self) -> Result<Option<ToServerMessage>, TransportError> {
        loop {
            match self.inner.recv().await? {
                Some(ToServerMessage::ExecutorResponse(response)) => {
                    self.handler.handle_response(*response).await;
                }
                Some(ToServerMessage::ExecutorEvent(event)) => {
                    self.handler.handle_event(*event).await;
                }
                other => return Ok(other),
            }
        }
    }
}

impl<Sender: Clone> Clone for ListedConnection<Sender> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            connection: Arc::clone(&self.connection),
            executor_tx: self.executor_tx.clone(),
            metadata: self.metadata.clone(),
            connected_at: self.connected_at,
        }
    }
}

/// Every harness's live runtime connection and its session-independent lease channels.
pub struct RuntimeRegistry<Sender> {
    connections: DashMap<HarnessId, ListedConnection<Sender>>,
    /// Active lease channels indexed by `(lease_id, generation)` -> `(HarnessId, RuntimeConnectionId)`.
    lease_channels: DashMap<LeaseKey, (HarnessId, RuntimeConnectionId)>,
    /// Shared executor handler correlating responses, tracking inventory, and fanning out events.
    executor_handler: Arc<PendingExecutorHandler>,
    /// Owning connection for each in-flight executor `request_id` so disconnects drop only stale waiters.
    pending_request_owners: DashMap<String, RuntimeConnectionId>,
    /// O(1) index from live `RuntimeConnectionId` to the harness it serves
    /// and its `TransportKind`, so session hot paths resolve either without
    /// querying Postgres.
    connection_transports: DashMap<RuntimeConnectionId, (HarnessId, TransportKind)>,
    presence: Option<Arc<dyn HarnessPresence>>,
    live_sessions: Option<mpsc::UnboundedSender<LiveRuntimeSessions>>,
}

impl<Sender> Default for RuntimeRegistry<Sender> {
    fn default() -> Self {
        Self {
            connections: DashMap::new(),
            lease_channels: DashMap::new(),
            executor_handler: Arc::new(PendingExecutorHandler::default()),
            pending_request_owners: DashMap::new(),
            connection_transports: DashMap::new(),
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
            connection_transports: DashMap::new(),
            presence: Some(presence),
            live_sessions: Some(live_sessions),
            ..Self::default()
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

    /// The dial a harness's runtime is connected on here, if any.
    #[must_use]
    pub fn connection_of(&self, harness: HarnessId) -> Option<RuntimeConnectionId> {
        self.connections.get(&harness).map(|listed| listed.id)
    }

    /// Negotiated executor capabilities for a connected harness, if any.
    #[must_use]
    pub fn executor_capabilities(&self, harness: HarnessId) -> Option<ExecutorCapabilities> {
        self.connections
            .get(&harness)
            .map(|entry| entry.metadata.accepts.executor)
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
            Some(cap) => entry.metadata.accepts.executor.supports(cap),
            None => entry.metadata.accepts.executor.leases,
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
            negotiated: entry.metadata.accepts.executor,
        })
    }

    /// Release a lease channel binding from the in-memory routing table.
    pub fn unbind_lease_channel(&self, key: &LeaseKey) {
        self.lease_channels.remove(key);
    }

    /// Subscribe to asynchronous [`ExecutorEvent`] frames from all connected runtimes.
    #[must_use]
    pub fn subscribe_executor_events(&self) -> broadcast::Receiver<ExecutorEvent> {
        self.executor_handler.subscribe_events()
    }

    /// Last lease inventory reported by `harness`, if any.
    #[must_use]
    pub fn lease_inventory(&self, harness: HarnessId) -> Option<CachedLeaseInventory> {
        self.executor_handler.lease_inventory(&harness.to_string())
    }

    /// Number of currently pending in-flight executor RPC waiters.
    #[must_use]
    pub fn pending_executor_count(&self) -> usize {
        self.executor_handler.pending_count()
    }

    /// The transport carrying `harness`'s live runtime connection, if any.
    #[must_use]
    pub fn transport_of(&self, harness: HarnessId) -> Option<TransportKind> {
        self.connections
            .get(&harness)
            .map(|listed| listed.metadata.transport)
    }

    /// The transport carrying a specific live `connection`, in O(1) memory.
    #[must_use]
    pub fn transport_of_connection(
        &self,
        connection: RuntimeConnectionId,
    ) -> Option<TransportKind> {
        self.connection_transports
            .get(&connection)
            .map(|entry| entry.value().1)
    }

    /// The harness a specific live `connection` serves, in O(1) memory. A
    /// redial's displaced connection keeps its harness until it closes.
    #[must_use]
    pub fn harness_of_connection(&self, connection: RuntimeConnectionId) -> Option<HarnessId> {
        self.connection_transports
            .get(&connection)
            .map(|entry| entry.value().0)
    }

    /// The dial metadata recorded for `harness`'s live runtime connection, if any.
    #[must_use]
    pub fn metadata_of(&self, harness: HarnessId) -> Option<RuntimeDialMetadata> {
        self.connections
            .get(&harness)
            .map(|listed| listed.metadata.clone())
    }

    /// Send an [`ExecutorRequest`] and await its correlated [`ExecutorResponse`]
    /// up to `timeout`, cleaning up pending entries on send error, timeout, or disconnect.
    ///
    /// If `request.channel.runtime_connection_id` is empty, it is pinned to the
    /// currently connected runtime connection for `harness`.
    pub async fn request_executor(
        &self,
        harness: HarnessId,
        mut request: ExecutorRequest,
        timeout: Duration,
    ) -> Result<ExecutorResponse, ExecutorChannelError> {
        let entry = self
            .connections
            .get(&harness)
            .map(|e| e.clone())
            .ok_or(ExecutorChannelError::NotConnected(harness))?;

        if request.channel.runtime_connection_id.is_empty() {
            request.channel.runtime_connection_id = entry.id.to_string();
        }
        if entry.id.to_string() != request.channel.runtime_connection_id
            || harness.to_string() != request.channel.harness_id
        {
            return Err(ExecutorChannelError::ChannelStale);
        }

        if !entry.metadata.accepts.executor.supports_payload(&request.payload) {
            return Err(ExecutorChannelError::CapabilityUnavailable);
        }

        let wire_len = serde_json::to_vec(&ToRuntimeMessage::ExecutorRequest(Box::new(
            request.clone(),
        )))
        .map_err(|_| ExecutorChannelError::MessageTooLarge)?
        .len();
        if wire_len > MAX_EXECUTOR_MESSAGE_BYTES {
            return Err(ExecutorChannelError::MessageTooLarge);
        }

        let request_id = request.request_id.clone();
        let rx = self
            .executor_handler
            .register(request_id.clone())
            .map_err(|err| match err {
                ExecutorServerError::DuplicateRequest => ExecutorChannelError::DuplicateRequest,
                ExecutorServerError::Timeout => ExecutorChannelError::Timeout,
                ExecutorServerError::Closed => ExecutorChannelError::TransportClosed,
            })?;
        self.pending_request_owners
            .insert(request_id.clone(), entry.id);

        let is_stop = matches!(request.payload, ExecutorRequestPayload::LeaseStop { .. });
        let lease_key = request.channel.lease_key();

        if entry
            .executor_tx
            .send(ToRuntimeMessage::ExecutorRequest(Box::new(request)))
            .await
            .is_err()
        {
            self.pending_request_owners.remove(&request_id);
            self.executor_handler.cancel(&request_id);
            return Err(ExecutorChannelError::TransportClosed);
        }

        if is_stop {
            self.lease_channels.remove(&lease_key);
        }

        let result = self
            .executor_handler
            .await_response(&request_id, rx, timeout)
            .await;
        self.pending_request_owners.remove(&request_id);
        result.map_err(|err| match err {
            ExecutorServerError::Timeout => ExecutorChannelError::Timeout,
            ExecutorServerError::Closed => ExecutorChannelError::TransportClosed,
            ExecutorServerError::DuplicateRequest => ExecutorChannelError::DuplicateRequest,
        })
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

        if !entry.metadata.accepts.executor.supports_payload(&request.payload) {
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
            agent_session_core::connection::ModelProbeError,
        >,
    > {
        let (connection, transport) = self
            .connections
            .get(&harness)
            .map(|entry| (Arc::clone(&entry.connection), entry.metadata.transport))?;
        let span = tracing::info_span!(
            "agent.runtime.probe_models",
            %harness,
            agent.runtime.transport = transport.as_str(),
            agent.runtime.rpc_outcome = tracing::field::Empty,
            agent.runtime.error_category = tracing::field::Empty,
            agent.runtime.duration_ms = tracing::field::Empty,
        );
        let started = Instant::now();
        let result = connection.probe_models().instrument(span.clone()).await;
        let elapsed = started.elapsed();
        let (outcome, error_category) = match &result {
            Ok(_) => (RuntimeRpcOutcome::Ok, ErrorCategory::None),
            Err(error) => {
                let category = ErrorCategory::from_model_probe_error(error);
                (RuntimeRpcOutcome::from_error_category(category), category)
            }
        };
        span.record("agent.runtime.rpc_outcome", outcome.as_str());
        span.record("agent.runtime.error_category", error_category.as_str());
        span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
        HarnessMetrics::global().record_runtime_rpc(
            RuntimeRpcOperation::ProbeModels,
            transport,
            outcome,
            error_category,
            elapsed,
        );
        Some(result)
    }

    /// Ask a harness's live runtime to probe a fresh ACP process under a single
    /// bounded deadline, emitting one `agent.runtime.probe_models` span and one
    /// metric sample only when this replica holds `harness`.
    ///
    /// Returns `None` when this replica holds no live connection for `harness`.
    pub async fn probe_models_with_timeout(
        &self,
        harness: HarnessId,
        timeout: Duration,
    ) -> Option<
        Result<
            Result<
                Vec<agent_client_protocol::schema::v1::SessionConfigOption>,
                agent_session_core::connection::ModelProbeError,
            >,
            tokio::time::error::Elapsed,
        >,
    > {
        let (connection, transport) = self
            .connections
            .get(&harness)
            .map(|entry| (Arc::clone(&entry.connection), entry.metadata.transport))?;
        let span = tracing::info_span!(
            "agent.runtime.probe_models",
            %harness,
            agent.runtime.transport = transport.as_str(),
            agent.runtime.rpc_outcome = tracing::field::Empty,
            agent.runtime.error_category = tracing::field::Empty,
            agent.runtime.duration_ms = tracing::field::Empty,
        );
        let started = Instant::now();
        let result = tokio::time::timeout(timeout, connection.probe_models())
            .instrument(span.clone())
            .await;
        let elapsed = started.elapsed();
        let (outcome, error_category) = match &result {
            Ok(Ok(_)) => (RuntimeRpcOutcome::Ok, ErrorCategory::None),
            Ok(Err(error)) => {
                let category = ErrorCategory::from_model_probe_error(error);
                (RuntimeRpcOutcome::from_error_category(category), category)
            }
            Err(_) => (RuntimeRpcOutcome::Timeout, ErrorCategory::Timeout),
        };
        span.record("agent.runtime.rpc_outcome", outcome.as_str());
        span.record("agent.runtime.error_category", error_category.as_str());
        span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
        HarnessMetrics::global().record_runtime_rpc(
            RuntimeRpcOperation::ProbeModels,
            transport,
            outcome,
            error_category,
            elapsed,
        );
        Some(result)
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
        self.attach_with_metadata(
            harness,
            carrier,
            RuntimeDialMetadata {
                transport: TransportKind::Ws,
                client_version: ClientVersion::unknown(),
                accepts,
            },
        );
    }

    /// [`Self::attach`] a runtime along with its dial-time transport and
    /// sanitized client version metadata.
    pub fn attach_with_metadata<Carrier>(
        self: &Arc<Self>,
        harness: HarnessId,
        carrier: Carrier,
        metadata: RuntimeDialMetadata,
    ) where
        Carrier: Transport<ToRuntimeMessage, ToServerMessage, Sender = Sender>,
    {
        let (sender, receiver) = carrier.split();
        let executor_tx = sender.clone();
        let intercepted = ExecutorInterceptReceiver {
            inner: receiver,
            handler: Arc::clone(&self.executor_handler),
        };
        let connection = RuntimeConnection::connect(ReassembledTransport(sender, intercepted));
        let transport = metadata.transport;
        let listed = ListedConnection {
            id: connection.id(),
            connection,
            executor_tx,
            metadata,
            connected_at: Instant::now(),
        };

        // Listed before it is watched: a socket that dies immediately would
        // otherwise have its eviction run before the entry it is meant to
        // remove exists, leaving the dead connection listed for good.
        self.connection_transports
            .insert(listed.id, (harness, transport));
        if let Some(displaced) = self.connections.insert(harness, listed.clone()) {
            displaced.connection.evict();
            // Evict any lease channel bindings pinned to the displaced connection id:
            // leases never silently re-open on reconnect without explicit reconciliation.
            self.evict_connection_leases(displaced.id);
            tracing::info!(
                %harness,
                connection = %listed.id,
                displaced_connection = %displaced.id,
                transport = %listed.metadata.transport,
                client_version = %listed.metadata.client_version,
                disconnect_reason = %DisconnectReason::Displaced,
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
                transport,
                Arc::clone(&listed.connection),
                live_sessions.clone(),
            ));
        }
        self.watch_for_close(harness, listed, connected_write);
    }

    /// Drop every lease channel binding and pending executor RPC waiter
    /// associated with a closed or displaced connection.
    fn evict_connection_leases(&self, connection_id: RuntimeConnectionId) {
        self.lease_channels
            .retain(|_, (_, bound_conn)| *bound_conn != connection_id);
        let stale_requests: Vec<String> = self
            .pending_request_owners
            .iter()
            .filter(|entry| *entry.value() == connection_id)
            .map(|entry| entry.key().clone())
            .collect();
        for request_id in &stale_requests {
            self.pending_request_owners.remove(request_id);
        }
        self.executor_handler.cancel_many(stale_requests);
    }

    /// Tell presence which connections this process still holds.
    ///
    /// A connection can close between the snapshot and the renewal's write,
    /// which then restores the row its close deleted. A close leaves the
    /// registry before it deletes its row, so a restored connection the
    /// registry no longer holds closed in between, and is closed again. Off
    /// the renewal's path: a close can wait on locks, and a late renewal lets
    /// every lease here lapse. Each undo runs inside this renewal's span, so
    /// the restore and its second close read as one trace; a replica holding
    /// nothing renews nothing and opens no span.
    pub async fn renew_presence(&self) {
        let Some(presence) = &self.presence else {
            return;
        };

        let live: Vec<_> = self
            .connections
            .iter()
            .map(|entry| (*entry.key(), entry.id))
            .collect();
        if live.is_empty() {
            return;
        }
        let span = tracing::info_span!(
            "harness.registry.renew",
            connections = live.len(),
            restored = tracing::field::Empty,
            undone = tracing::field::Empty,
        );
        let restored = Arc::clone(presence)
            .renew(live)
            .instrument(span.clone())
            .await;
        let _entered = span.enter();
        span.record("restored", restored.len());
        let mut undone = 0usize;
        for (harness, connection) in restored {
            if self.connection_of(harness) == Some(connection) {
                continue;
            }
            undone += 1;
            tracing::warn!(
                telemetry_event = "harness_runtime_lease_restore_undone",
                %harness,
                %connection,
                "a renewal restored a connection that closed while it ran; closing it again"
            );
            tokio::spawn(
                Arc::clone(presence)
                    .disconnected(harness, connection)
                    .instrument(span.clone()),
            );
        }
        span.record("undone", undone);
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
        // Only if it is still this connection: a redial that already replaced
        // it owns the entry now, and evicting that would take the live socket
        // down along with the dead one.
        self.connection_transports.remove(&listed.id);
        let removed = self
            .connections
            .remove_if(&harness, |_, current| current.id == listed.id)
            .is_some();
        let reason = if removed {
            DisconnectReason::TransportClosed
        } else {
            DisconnectReason::Displaced
        };
        let duration = listed.connected_at.elapsed();
        let harness_variant = announced_harness_variant(&listed.connection);
        HarnessMetrics::global().record_runtime_disconnect(
            listed.metadata.transport,
            reason,
            harness_variant,
            duration,
        );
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
                transport = %listed.metadata.transport,
                client_version = %listed.metadata.client_version,
                disconnect_reason = %reason,
                harness_variant = %harness_variant,
                duration_ms = duration_ms_i64(duration),
                "dropped this harness's closed runtime connection"
            );
        }
    }
}

/// Extract the bounded [`HarnessVariant`] from a connection's completed ACP
/// `initialize` handshake, when one has finished.
fn announced_harness_variant<Sender>(connection: &RuntimeConnection<Sender>) -> HarnessVariant
where
    Sender: TransportSender<ToRuntimeMessage>,
{
    let handshake = connection.handshake();
    let status = handshake.borrow();
    let HandshakeStatus::ReadyWithContext { context, .. } = &*status else {
        return HarnessVariant::Unknown;
    };
    let ToServerMessage::Acp(AcpMessage(RawJsonRpcMessage::Response(AcpResponse::Result {
        result,
        ..
    }))) = &context.response
    else {
        return HarnessVariant::Unknown;
    };
    serde_json::from_value::<InitializeResponse>(result.clone())
        .ok()
        .and_then(|response| response.agent_info)
        .map(|info| HarnessVariant::from_fold_harness(FoldHarness::from_agent_info(&info.name)))
        .unwrap_or(HarnessVariant::Unknown)
}

/// Record a dial with presence, and when that bound an agent, tell the
/// runtime to re-read its agents.
///
/// A Macro computer gets its first agent on its first connect. Told now
/// rather than at its next poll, the runtime covers that agent at once, so a
/// session requested the moment the computer is ready reaches it. Only a
/// runtime that said it accepts the message gets it: an older one would log
/// every one it is sent as malformed.
async fn record_connected<Sender>(
    presence: Arc<dyn HarnessPresence>,
    harness: HarnessId,
    listed: ListedConnection<Sender>,
) where
    Sender: TransportSender<ToRuntimeMessage>,
{
    let recorded = presence
        .connected(harness, listed.id, listed.metadata.accepts)
        .await;
    if recorded != ConnectionRecorded::AgentBound || !listed.metadata.accepts.agents_changed {
        return;
    }
    if let Err(error) = listed.connection.agents_changed().await {
        tracing::debug!(%harness, error = %error, "could not tell the runtime its agents changed");
    }
}

#[tracing::instrument(
    name = "agent.runtime.live_sessions",
    skip_all,
    fields(
        %harness,
        agent.runtime.transport = transport.as_str(),
        agent.runtime.live_sessions = tracing::field::Empty,
        agent.runtime.rpc_outcome = tracing::field::Empty,
        agent.runtime.error_category = tracing::field::Empty,
        agent.runtime.duration_ms = tracing::field::Empty,
    )
)]
async fn report_live_sessions<Sender>(
    harness: HarnessId,
    transport: TransportKind,
    connection: Arc<RuntimeConnection<Sender>>,
    live_sessions: mpsc::UnboundedSender<LiveRuntimeSessions>,
) where
    Sender: TransportSender<ToRuntimeMessage>,
{
    let span = tracing::Span::current();
    let started = Instant::now();
    let listed = match tokio::time::timeout(LIVE_SESSIONS_TIMEOUT, connection.list_sessions()).await
    {
        Ok(Ok(listed)) => {
            let elapsed = started.elapsed();
            span.record("agent.runtime.rpc_outcome", RuntimeRpcOutcome::Ok.as_str());
            span.record("agent.runtime.error_category", ErrorCategory::None.as_str());
            span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
            HarnessMetrics::global().record_runtime_rpc(
                RuntimeRpcOperation::ListSessions,
                transport,
                RuntimeRpcOutcome::Ok,
                ErrorCategory::None,
                elapsed,
            );
            listed
        }
        Ok(Err(error)) => {
            let elapsed = started.elapsed();
            let category = ErrorCategory::from_list_sessions_error(&error);
            span.record(
                "agent.runtime.rpc_outcome",
                RuntimeRpcOutcome::Error.as_str(),
            );
            span.record("agent.runtime.error_category", category.as_str());
            span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
            HarnessMetrics::global().record_runtime_rpc(
                RuntimeRpcOperation::ListSessions,
                transport,
                RuntimeRpcOutcome::Error,
                category,
                elapsed,
            );
            tracing::debug!(error_category = %category, "the runtime listed no live sessions");
            return;
        }
        Err(_) => {
            let elapsed = started.elapsed();
            span.record(
                "agent.runtime.rpc_outcome",
                RuntimeRpcOutcome::Timeout.as_str(),
            );
            span.record(
                "agent.runtime.error_category",
                ErrorCategory::Timeout.as_str(),
            );
            span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
            HarnessMetrics::global().record_runtime_rpc(
                RuntimeRpcOperation::ListSessions,
                transport,
                RuntimeRpcOutcome::Timeout,
                ErrorCategory::Timeout,
                elapsed,
            );
            tracing::warn!(
                %harness,
                %transport,
                error_category = %ErrorCategory::Timeout,
                "the runtime did not list its live sessions in time"
            );
            return;
        }
    };
    span.record(
        "agent.runtime.live_sessions",
        i64::try_from(listed.len()).unwrap_or(i64::MAX),
    );
    if listed.is_empty() {
        return;
    }
    let _ = live_sessions.send(LiveRuntimeSessions {
        harness,
        acp_sessions: listed,
        span,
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

    async fn session_credential(
        &self,
        bot: BotId,
        session: &SessionId,
    ) -> Option<PresentedCredential> {
        let harness = match self.bindings.harness_for(bot).await {
            Ok(harness) => harness?,
            Err(error) => {
                tracing::warn!(error = ?error, %bot, "bot-to-harness resolution failed");
                return None;
            }
        };
        let (connection, transport) = self
            .registry
            .connections
            .get(&harness)
            .map(|entry| (Arc::clone(&entry.connection), entry.metadata.transport))?;
        let span = tracing::Span::current();
        span.record("agent.runtime.transport", transport.as_str());
        let started = Instant::now();
        match tokio::time::timeout(
            SESSION_CREDENTIAL_TIMEOUT,
            connection.session_credential(session),
        )
        .await
        {
            Ok(Ok(credential)) => {
                let elapsed = started.elapsed();
                span.record("agent.runtime.rpc_outcome", RuntimeRpcOutcome::Ok.as_str());
                span.record("agent.runtime.error_category", ErrorCategory::None.as_str());
                span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
                HarnessMetrics::global().record_runtime_rpc(
                    RuntimeRpcOperation::SessionCredential,
                    transport,
                    RuntimeRpcOutcome::Ok,
                    ErrorCategory::None,
                    elapsed,
                );
                credential
            }
            Ok(Err(error)) => {
                let elapsed = started.elapsed();
                let category = ErrorCategory::from_list_sessions_error(&error);
                span.record(
                    "agent.runtime.rpc_outcome",
                    RuntimeRpcOutcome::Error.as_str(),
                );
                span.record("agent.runtime.error_category", category.as_str());
                span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
                HarnessMetrics::global().record_runtime_rpc(
                    RuntimeRpcOperation::SessionCredential,
                    transport,
                    RuntimeRpcOutcome::Error,
                    category,
                    elapsed,
                );
                tracing::warn!(
                    error_category = %category,
                    %transport,
                    "the runtime could not present its agent's credential"
                );
                None
            }
            Err(_) => {
                let elapsed = started.elapsed();
                span.record(
                    "agent.runtime.rpc_outcome",
                    RuntimeRpcOutcome::Timeout.as_str(),
                );
                span.record(
                    "agent.runtime.error_category",
                    ErrorCategory::Timeout.as_str(),
                );
                span.record("agent.runtime.duration_ms", duration_ms_i64(elapsed));
                HarnessMetrics::global().record_runtime_rpc(
                    RuntimeRpcOperation::SessionCredential,
                    transport,
                    RuntimeRpcOutcome::Timeout,
                    ErrorCategory::Timeout,
                    elapsed,
                );
                tracing::warn!(
                    error_category = %ErrorCategory::Timeout,
                    %transport,
                    "the runtime did not present its agent's credential in time"
                );
                None
            }
        }
    }

    async fn bound_harness(&self, bot: BotId) -> anyhow::Result<Option<HarnessId>> {
        self.bindings.harness_for(bot).await
    }

    async fn runtime_online(&self, harness: HarnessId) -> anyhow::Result<bool> {
        self.bindings.runtime_online(harness).await
    }

    fn is_connected(&self, harness: HarnessId) -> bool {
        self.registry.is_connected(harness)
    }

    fn connection_of(&self, harness: HarnessId) -> Option<RuntimeConnectionId> {
        self.registry.connection_of(harness)
    }

    fn transport_of(&self, harness: HarnessId) -> Option<TransportKind> {
        self.registry.transport_of(harness)
    }

    fn transport_of_connection(&self, connection: RuntimeConnectionId) -> Option<TransportKind> {
        self.registry.transport_of_connection(connection)
    }

    fn harness_of_connection(&self, connection: RuntimeConnectionId) -> Option<HarnessId> {
        self.registry.harness_of_connection(connection)
    }

    async fn access_facts(
        &self,
        bot: BotId,
        actor: Option<&rox_user_id::user_id::RoxUserIdStr<'static>>,
    ) -> anyhow::Result<Option<crate::model::RuntimeAccessFacts>> {
        self.bindings.access_facts(bot, actor).await
    }

    async fn sessions_on_harness(
        &self,
        harness: HarnessId,
        acp_sessions: &[SessionId],
    ) -> anyhow::Result<crate::model::ListedSessions> {
        self.bindings
            .sessions_on_harness(harness, acp_sessions)
            .await
    }
}

#[cfg(test)]
mod executor_bridge_tests {
    use super::*;
    use agent_runtime_protocol_core::schema::executor::{
        ExecutorEventPayload, ExecutorResponsePayload,
    };

    struct LoopbackTransport {
        tx: mpsc::UnboundedSender<ToRuntimeMessage>,
        rx: mpsc::UnboundedReceiver<ToServerMessage>,
    }

    impl Transport<ToRuntimeMessage, ToServerMessage> for LoopbackTransport {
        type Sender = mpsc::UnboundedSender<ToRuntimeMessage>;
        type Receiver = mpsc::UnboundedReceiver<ToServerMessage>;

        fn split(self) -> (Self::Sender, Self::Receiver) {
            (self.tx, self.rx)
        }
    }

    fn loopback_pair() -> (
        LoopbackTransport,
        mpsc::UnboundedReceiver<ToRuntimeMessage>,
        mpsc::UnboundedSender<ToServerMessage>,
    ) {
        let (to_runtime_tx, to_runtime_rx) = mpsc::unbounded_channel();
        let (to_server_tx, to_server_rx) = mpsc::unbounded_channel();
        (
            LoopbackTransport {
                tx: to_runtime_tx,
                rx: to_server_rx,
            },
            to_runtime_rx,
            to_server_tx,
        )
    }

    #[tokio::test]
    async fn request_executor_correlates_without_leaking_to_acp() {
        let registry = RuntimeRegistry::new();
        let (transport, mut from_server, to_server) = loopback_pair();
        let accepts = RuntimeAccepts {
            agents_changed: false,
            executor: ExecutorCapabilities::from_header_tokens(["leases", "files"]),
        };
        registry.attach_accepting(HarnessId::TEST_A, transport, accepts);
        let conn_id = registry
            .connection_of(HarnessId::TEST_A)
            .expect("connected");

        let responder = tokio::spawn(async move {
            let Some(ToRuntimeMessage::ExecutorRequest(req)) = from_server.recv().await else {
                panic!("expected executor request");
            };
            to_server
                .send(ToServerMessage::ExecutorEvent(Box::new(ExecutorEvent {
                    channel: req.channel.clone(),
                    seq: 0,
                    payload: ExecutorEventPayload::LeaseInventoryPush {
                        boot_id: "boot-reg".to_owned(),
                        leases: Vec::new(),
                    },
                })))
                .expect("event sends");
            to_server
                .send(ToServerMessage::ExecutorResponse(Box::new(
                    ExecutorResponse {
                        request_id: req.request_id,
                        channel: req.channel,
                        payload: ExecutorResponsePayload::LeaseInventory {
                            boot_id: "boot-reg".to_owned(),
                            leases: Vec::new(),
                        },
                    },
                )))
                .expect("response sends");
        });

        let mut events = registry.subscribe_executor_events();
        let req = ExecutorRequest {
            request_id: "req-reg-1".to_owned(),
            channel: LeaseChannelAddress::new(
                "lease-1",
                1,
                HarnessId::TEST_A.to_string(),
                conn_id.to_string(),
            ),
            payload: ExecutorRequestPayload::LeaseInventoryRequest,
        };
        let resp = registry
            .request_executor(HarnessId::TEST_A, req, Duration::from_secs(1))
            .await
            .expect("response received");
        assert!(matches!(
            resp.payload,
            ExecutorResponsePayload::LeaseInventory { ref boot_id, .. } if boot_id == "boot-reg"
        ));
        let evt = tokio::time::timeout(Duration::from_secs(1), events.recv())
            .await
            .expect("event arrives")
            .expect("broadcast open");
        assert!(matches!(
            evt.payload,
            ExecutorEventPayload::LeaseInventoryPush { .. }
        ));
        assert_eq!(registry.pending_executor_count(), 0);
        assert_eq!(
            registry
                .lease_inventory(HarnessId::TEST_A)
                .expect("inventory cached")
                .boot_id,
            "boot-reg"
        );
        responder.await.expect("responder done");
    }

    #[tokio::test]
    async fn request_executor_cleans_up_on_timeout_and_redial() {
        let registry = RuntimeRegistry::new();
        let (transport, _from_server, _to_server) = loopback_pair();
        let accepts = RuntimeAccepts {
            agents_changed: false,
            executor: ExecutorCapabilities::from_header_tokens(["leases"]),
        };
        registry.attach_accepting(HarnessId::TEST_A, transport, accepts);

        let timeout_req = ExecutorRequest {
            request_id: "req-timeout".to_owned(),
            channel: LeaseChannelAddress::new("lease-1", 1, HarnessId::TEST_A.to_string(), ""),
            payload: ExecutorRequestPayload::LeaseInventoryRequest,
        };
        let err = registry
            .request_executor(HarnessId::TEST_A, timeout_req, Duration::from_millis(20))
            .await
            .expect_err("must time out");
        assert_eq!(err, ExecutorChannelError::Timeout);
        assert_eq!(registry.pending_executor_count(), 0);
        assert!(registry.pending_request_owners.is_empty());

        let (transport2, _from_server2, _to_server2) = loopback_pair();
        let wait_reg = Arc::clone(&registry);
        let waiter = tokio::spawn(async move {
            wait_reg
                .request_executor(
                    HarnessId::TEST_A,
                    ExecutorRequest {
                        request_id: "req-displaced".to_owned(),
                        channel: LeaseChannelAddress::new(
                            "lease-1",
                            1,
                            HarnessId::TEST_A.to_string(),
                            "",
                        ),
                        payload: ExecutorRequestPayload::LeaseInventoryRequest,
                    },
                    Duration::from_secs(2),
                )
                .await
        });
        while registry.pending_executor_count() == 0 {
            tokio::task::yield_now().await;
        }
        registry.attach_accepting(HarnessId::TEST_A, transport2, accepts);
        let err = waiter.await.expect("task completes").expect_err("displaced");
        assert_eq!(err, ExecutorChannelError::TransportClosed);
        assert_eq!(registry.pending_executor_count(), 0);
        assert!(registry.pending_request_owners.is_empty());
    }
}
