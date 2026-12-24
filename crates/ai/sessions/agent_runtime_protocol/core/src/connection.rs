//! Role-oriented logical protocol connections.
//!
//! A connection hosts one ACP execution plus session-independent executor
//! traffic multiplexed over the same stream. Executor frames are dispatched to
//! an [`ExecutorRequestHandler`] on the runtime side and an
//! [`ExecutorServerHandler`] on the server side without touching the ACP
//! channel.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use agent_client_protocol::schema::v1::SessionConfigOption;
use agent_client_protocol::{Channel as AcpChannel, TransportFrame};
use futures::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{broadcast, oneshot};
use tokio::task::JoinSet;

use crate::channel::Channel;
use crate::schema::executor::LeaseInventoryEntry;
use crate::schema::v0::{
    AcpMessage, ExecutorErrorCode, ExecutorEvent, ExecutorEventPayload, ExecutorRequest,
    ExecutorResponse, ExecutorResponsePayload, ModelProbeResult, SystemEvent, ToRuntimeMessage,
    ToServerMessage,
};

#[cfg(test)]
mod test;

/// The logical channel carried by an Agent Service's side of a connection.
pub type ServerChannel = Channel<ToRuntimeMessage, ToServerMessage>;
/// The logical channel carried by an Agent Runtime's side of a connection.
pub type RuntimeChannel = Channel<ToServerMessage, ToRuntimeMessage>;

/// Handles a system event delivered to an Agent Service.
///
/// Use `()` when the connection only carries ACP. It ignores any system event.
pub trait SystemEventHandler: Send + Sync + 'static {
    /// Observe a runtime or agent state transition.
    fn handle(&self, event: SystemEvent) -> impl Future<Output = ()> + Send;
}

impl SystemEventHandler for () {
    fn handle(&self, _event: SystemEvent) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

/// Handles executor responses and events arriving on a server-side connection.
///
/// Use `()` when the server connection does not participate in executor leases.
pub trait ExecutorServerHandler: Send + Sync + 'static {
    /// Observe a correlated executor response.
    fn handle_response(&self, response: ExecutorResponse) -> impl Future<Output = ()> + Send;
    /// Observe an asynchronous executor lease event.
    fn handle_event(&self, event: ExecutorEvent) -> impl Future<Output = ()> + Send;
}

impl ExecutorServerHandler for () {
    fn handle_response(&self, _response: ExecutorResponse) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }

    fn handle_event(&self, _event: ExecutorEvent) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

/// Handles connection-level requests to inspect a fresh ACP subprocess.
pub trait ModelProbeHandler: Send + Sync + 'static {
    /// Return the raw `session/new` options or a safe error message.
    fn probe(&self) -> impl Future<Output = Result<Vec<SessionConfigOption>, String>> + Send;
}

impl ModelProbeHandler for () {
    async fn probe(&self) -> Result<Vec<SessionConfigOption>, String> {
        Err("model probing is not configured on this runtime".to_owned())
    }
}

/// Handles session-independent executor requests on the runtime side.
pub trait ExecutorRequestHandler: Send + Sync + 'static {
    /// Handle one [`ExecutorRequest`] and optionally emit asynchronous events via `events`.
    fn handle_executor(
        &self,
        request: ExecutorRequest,
        events: UnboundedSender<ToServerMessage>,
    ) -> impl Future<Output = ExecutorResponse> + Send;
}

impl ExecutorRequestHandler for () {
    async fn handle_executor(
        &self,
        request: ExecutorRequest,
        _events: UnboundedSender<ToServerMessage>,
    ) -> ExecutorResponse {
        ExecutorResponse {
            request_id: request.request_id,
            channel: request.channel,
            payload: ExecutorResponsePayload::Rejected {
                code: ExecutorErrorCode::ExecutorUnavailable,
                detail: "executor handler is not configured on this runtime".to_owned(),
            },
        }
    }
}

/// A failure while using a logical protocol connection.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConnectionError {
    /// The logical connection has closed.
    #[error("connection closed")]
    Closed,
}

/// A failure while waiting for a correlated [`ExecutorResponse`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExecutorServerError {
    /// The connection closed or the pending waiter was cancelled before a reply arrived.
    #[error("executor connection closed before response arrived")]
    Closed,
    /// The response deadline elapsed before the runtime answered.
    #[error("executor request timed out")]
    Timeout,
    /// Another in-flight request is already registered with the same `request_id`.
    #[error("duplicate in-flight executor request id")]
    DuplicateRequest,
}

/// Cached lease inventory snapshot reported by a connected runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedLeaseInventory {
    /// Runtime process boot identifier.
    pub boot_id: String,
    /// Live leases reported by the runtime.
    pub leases: Vec<LeaseInventoryEntry>,
}

/// Default buffer size for fanned-out [`ExecutorEvent`] notifications.
const DEFAULT_EXECUTOR_EVENT_CAPACITY: usize = 256;

struct PendingExecutorInner {
    pending: Mutex<HashMap<String, oneshot::Sender<ExecutorResponse>>>,
    inventories: Mutex<HashMap<String, CachedLeaseInventory>>,
    events: broadcast::Sender<ExecutorEvent>,
}

/// Concrete [`ExecutorServerHandler`] tracking pending request waiters,
/// latest lease inventory per harness, and an event broadcast fan-out channel.
#[derive(Clone)]
pub struct PendingExecutorHandler {
    inner: Arc<PendingExecutorInner>,
}

impl Default for PendingExecutorHandler {
    fn default() -> Self {
        Self::new(DEFAULT_EXECUTOR_EVENT_CAPACITY)
    }
}

impl PendingExecutorHandler {
    /// Create a handler with the requested event broadcast buffer capacity.
    #[must_use]
    pub fn new(event_capacity: usize) -> Self {
        let (events, _) = broadcast::channel(event_capacity.max(1));
        Self {
            inner: Arc::new(PendingExecutorInner {
                pending: Mutex::new(HashMap::new()),
                inventories: Mutex::new(HashMap::new()),
                events,
            }),
        }
    }

    /// Register a waiter for `request_id` before sending the request.
    pub fn register(
        &self,
        request_id: String,
    ) -> Result<oneshot::Receiver<ExecutorResponse>, ExecutorServerError> {
        let mut pending = self
            .inner
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if pending.contains_key(&request_id) {
            return Err(ExecutorServerError::DuplicateRequest);
        }
        let (tx, rx) = oneshot::channel();
        pending.insert(request_id, tx);
        Ok(rx)
    }

    /// Remove a pending waiter (for example after a send failure or timeout).
    pub fn cancel(&self, request_id: &str) {
        let mut pending = self
            .inner
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        pending.remove(request_id);
    }

    /// Remove multiple pending waiters at once (for example on connection teardown).
    pub fn cancel_many<I, S>(&self, request_ids: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut pending = self
            .inner
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for request_id in request_ids {
            pending.remove(request_id.as_ref());
        }
    }

    /// Drop every pending waiter so callers fail promptly on disconnect.
    pub fn fail_all(&self) {
        let mut pending = self
            .inner
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        pending.clear();
    }

    /// Await a registered response, removing the pending entry on timeout.
    pub async fn await_response(
        &self,
        request_id: &str,
        rx: oneshot::Receiver<ExecutorResponse>,
        timeout: Duration,
    ) -> Result<ExecutorResponse, ExecutorServerError> {
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(_)) => {
                self.cancel(request_id);
                Err(ExecutorServerError::Closed)
            }
            Err(_) => {
                self.cancel(request_id);
                Err(ExecutorServerError::Timeout)
            }
        }
    }

    /// Number of currently pending in-flight requests.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.inner
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Subscribe to asynchronous [`ExecutorEvent`] frames fanned out by this handler.
    #[must_use]
    pub fn subscribe_events(&self) -> broadcast::Receiver<ExecutorEvent> {
        self.inner.events.subscribe()
    }

    /// Last lease inventory reported for `harness_id`, if any.
    #[must_use]
    pub fn lease_inventory(&self, harness_id: &str) -> Option<CachedLeaseInventory> {
        self.inner
            .inventories
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(harness_id)
            .cloned()
    }

    /// Replace the cached lease inventory for `harness_id`.
    pub fn record_inventory(
        &self,
        harness_id: String,
        boot_id: String,
        leases: Vec<LeaseInventoryEntry>,
    ) {
        let mut inventories = self
            .inner
            .inventories
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        inventories.insert(harness_id, CachedLeaseInventory { boot_id, leases });
    }

    /// Clear cached lease inventory for `harness_id`.
    pub fn clear_inventory(&self, harness_id: &str) {
        let mut inventories = self
            .inner
            .inventories
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        inventories.remove(harness_id);
    }
}

impl ExecutorServerHandler for PendingExecutorHandler {
    async fn handle_response(&self, response: ExecutorResponse) {
        if let ExecutorResponsePayload::LeaseInventory {
            ref boot_id,
            ref leases,
        } = response.payload
        {
            self.record_inventory(
                response.channel.harness_id.clone(),
                boot_id.clone(),
                leases.clone(),
            );
        }
        let waiter = {
            let mut pending = self
                .inner
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            pending.remove(&response.request_id)
        };
        if let Some(waiter) = waiter {
            let _ = waiter.send(response);
        } else {
            tracing::debug!(
                request_id = %response.request_id,
                "dropping unsolicited or timed-out executor response"
            );
        }
    }

    async fn handle_event(&self, event: ExecutorEvent) {
        match &event.payload {
            ExecutorEventPayload::LeaseInventoryPush { boot_id, leases } => {
                self.record_inventory(
                    event.channel.harness_id.clone(),
                    boot_id.clone(),
                    leases.clone(),
                );
            }
            ExecutorEventPayload::LeaseExpiredLocally { .. } => {
                let mut inventories = self
                    .inner
                    .inventories
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if let Some(inv) = inventories.get_mut(&event.channel.harness_id) {
                    inv.leases.retain(|entry| {
                        !(entry.lease_id == event.channel.lease_id
                            && entry.generation == event.channel.generation)
                    });
                }
            }
            _ => {}
        }
        let _ = self.inner.events.send(event);
    }
}

/// Agent Service-side access to one logical runtime connection.
pub struct ServerConnection {
    outbound: UnboundedSender<ToRuntimeMessage>,
    driver: tokio::task::AbortHandle,
}

impl ServerConnection {
    /// Attach the service role to a logical message channel.
    #[must_use]
    pub fn connect<H>(channel: ServerChannel, system_events: H) -> (Self, AcpChannel)
    where
        H: SystemEventHandler,
    {
        Self::connect_with_executor(channel, system_events, ())
    }

    /// Attach the service role with an [`ExecutorServerHandler`] for lease-addressed
    /// executor responses and events.
    #[must_use]
    pub fn connect_with_executor<H, E>(
        channel: ServerChannel,
        system_events: H,
        executor: E,
    ) -> (Self, AcpChannel)
    where
        H: SystemEventHandler,
        E: ExecutorServerHandler,
    {
        let Channel {
            tx: outbound,
            rx: inbound,
        } = channel;
        let (acp, acp_driver) = AcpChannel::duplex();
        let driver = tokio::spawn(run_server(
            inbound,
            outbound.clone(),
            system_events,
            executor,
            acp_driver,
        ))
        .abort_handle();

        (Self { outbound, driver }, acp)
    }

    /// Send a session-independent [`ExecutorRequest`] to the runtime.
    pub fn send_executor_request(&self, request: ExecutorRequest) -> Result<(), ConnectionError> {
        self.outbound
            .send(ToRuntimeMessage::ExecutorRequest(Box::new(request)))
            .map_err(|_| ConnectionError::Closed)
    }

    /// Send an [`ExecutorRequest`] and wait for its correlated [`ExecutorResponse`]
    /// through `handler`, cleaning up the pending waiter on send failure or timeout.
    pub async fn request_executor(
        &self,
        request: ExecutorRequest,
        handler: &PendingExecutorHandler,
        timeout: Duration,
    ) -> Result<ExecutorResponse, ExecutorServerError> {
        let request_id = request.request_id.clone();
        let rx = handler.register(request_id.clone())?;
        if self.send_executor_request(request).is_err() {
            handler.cancel(&request_id);
            return Err(ExecutorServerError::Closed);
        }
        handler.await_response(&request_id, rx, timeout).await
    }
}

impl Drop for ServerConnection {
    fn drop(&mut self) {
        self.driver.abort();
    }
}

/// Agent Runtime-side access to one logical service connection.
pub struct RuntimeConnection {
    outbound: UnboundedSender<ToServerMessage>,
    driver: tokio::task::JoinHandle<()>,
}

impl RuntimeConnection {
    /// Attach the runtime role to a logical message channel.
    #[must_use]
    pub fn connect(channel: RuntimeChannel) -> (Self, AcpChannel) {
        Self::connect_with_handlers(channel, (), ())
    }

    /// Attach the runtime role and handle model probes outside the primary ACP process.
    #[must_use]
    pub fn connect_with_model_probe_handler<H>(
        channel: RuntimeChannel,
        model_probes: H,
    ) -> (Self, AcpChannel)
    where
        H: ModelProbeHandler,
    {
        Self::connect_with_handlers(channel, model_probes, ())
    }

    /// Attach the runtime role with both model probe and executor request handlers.
    #[must_use]
    pub fn connect_with_handlers<H, E>(
        channel: RuntimeChannel,
        model_probes: H,
        executor: E,
    ) -> (Self, AcpChannel)
    where
        H: ModelProbeHandler,
        E: ExecutorRequestHandler,
    {
        let Channel {
            tx: outbound,
            rx: inbound,
        } = channel;
        let (acp, acp_driver) = AcpChannel::duplex();
        let driver = tokio::spawn(run_runtime(
            inbound,
            outbound.clone(),
            acp_driver,
            Arc::new(model_probes),
            Arc::new(executor),
        ));
        (Self { outbound, driver }, acp)
    }

    /// Wait for the service transport to close, independently of the ACP peer.
    pub async fn closed(&mut self) {
        if !self.driver.is_finished() {
            let _ = (&mut self.driver).await;
        }
    }

    /// Send a system event notification to the Agent Service.
    pub fn system_event(&self, event: SystemEvent) -> Result<(), ConnectionError> {
        self.outbound
            .send(ToServerMessage::Event { event })
            .map_err(|_| ConnectionError::Closed)
    }

    /// Push an asynchronous [`ExecutorEvent`] to the Agent Service.
    pub fn executor_event(&self, event: ExecutorEvent) -> Result<(), ConnectionError> {
        self.outbound
            .send(ToServerMessage::ExecutorEvent(Box::new(event)))
            .map_err(|_| ConnectionError::Closed)
    }
}

impl Drop for RuntimeConnection {
    fn drop(&mut self) {
        self.driver.abort();
    }
}

async fn run_server<H, E>(
    mut inbound: tokio::sync::mpsc::UnboundedReceiver<ToServerMessage>,
    outbound: UnboundedSender<ToRuntimeMessage>,
    system_events: H,
    executor: E,
    mut acp: AcpChannel,
) where
    H: SystemEventHandler,
    E: ExecutorServerHandler,
{
    let mut acp_open = true;
    loop {
        tokio::select! {
            message = inbound.recv() => {
                let Some(message) = message else {
                    break;
                };
                match message {
                    ToServerMessage::Event { event } => {
                        system_events.handle(event).await;
                    }
                    ToServerMessage::Acp(AcpMessage(raw)) => {
                        if acp_open
                            && acp.tx.unbounded_send(TransportFrame::Single(raw)).is_err()
                        {
                            acp_open = false;
                        }
                    }
                    ToServerMessage::ModelProbeResponse { .. } => {
                        tracing::warn!("dropping a model probe response without a probe waiter");
                    }
                    ToServerMessage::ExecutorResponse(response) => {
                        executor.handle_response(*response).await;
                    }
                    ToServerMessage::ExecutorEvent(event) => {
                        executor.handle_event(*event).await;
                    }
                }
            }
            message = acp.rx.next(), if acp_open => {
                match message {
                    Some(TransportFrame::Single(raw)) => {
                        if outbound.send(ToRuntimeMessage::Acp(AcpMessage(raw))).is_err() {
                            break;
                        }
                    }
                    _ => acp_open = false,
                }
            }
        }
    }
}

#[cfg(test)]
mod executor_tests {
    use super::*;
    use crate::schema::executor::{ExecutorRequestPayload, LeaseChannelAddress};

    struct EchoExecutorHandler;

    impl ExecutorRequestHandler for EchoExecutorHandler {
        async fn handle_executor(
            &self,
            request: ExecutorRequest,
            _events: UnboundedSender<ToServerMessage>,
        ) -> ExecutorResponse {
            match request.payload {
                ExecutorRequestPayload::LeaseInventoryRequest => ExecutorResponse {
                    request_id: request.request_id,
                    channel: request.channel,
                    payload: ExecutorResponsePayload::LeaseInventory {
                        boot_id: "boot-test".to_owned(),
                        leases: Vec::new(),
                    },
                },
                ExecutorRequestPayload::LeaseStop { .. } => ExecutorResponse {
                    request_id: request.request_id,
                    channel: request.channel,
                    payload: ExecutorResponsePayload::LeaseStopped { released: true },
                },
                _ => ExecutorResponse {
                    request_id: request.request_id,
                    channel: request.channel,
                    payload: ExecutorResponsePayload::Rejected {
                        code: ExecutorErrorCode::ExecutorUnavailable,
                        detail: "unsupported in echo test".to_owned(),
                    },
                },
            }
        }
    }

    #[tokio::test]
    async fn server_connect_with_executor_correlates_request_and_response() {
        let (server_channel, runtime_channel) = Channel::duplex();
        let handler = PendingExecutorHandler::default();
        let (server, _server_acp) =
            ServerConnection::connect_with_executor(server_channel, (), handler.clone());
        let (runtime, _runtime_acp) =
            RuntimeConnection::connect_with_handlers(runtime_channel, (), EchoExecutorHandler);

        let mut events = handler.subscribe_events();
        let channel = LeaseChannelAddress::new("lease-1", 1, "harness-1", "conn-1");
        runtime
            .executor_event(ExecutorEvent {
                channel: channel.clone(),
                seq: 0,
                payload: ExecutorEventPayload::LeaseInventoryPush {
                    boot_id: "boot-push".to_owned(),
                    leases: Vec::new(),
                },
            })
            .expect("event sends");
        let pushed = tokio::time::timeout(Duration::from_secs(1), events.recv())
            .await
            .expect("event arrives")
            .expect("broadcast open");
        assert!(matches!(
            pushed.payload,
            ExecutorEventPayload::LeaseInventoryPush { .. }
        ));
        assert_eq!(
            handler
                .lease_inventory("harness-1")
                .expect("inventory recorded")
                .boot_id,
            "boot-push"
        );

        let request = ExecutorRequest {
            request_id: "req-echo-1".to_owned(),
            channel,
            payload: ExecutorRequestPayload::LeaseInventoryRequest,
        };
        let response = server
            .request_executor(request, &handler, Duration::from_secs(1))
            .await
            .expect("correlated response arrives");
        assert_eq!(response.request_id, "req-echo-1");
        assert!(matches!(
            response.payload,
            ExecutorResponsePayload::LeaseInventory { ref boot_id, .. } if boot_id == "boot-test"
        ));
        assert_eq!(handler.pending_count(), 0);
        assert_eq!(
            handler
                .lease_inventory("harness-1")
                .expect("inventory refreshed")
                .boot_id,
            "boot-test"
        );
    }

    #[tokio::test]
    async fn pending_handler_cleans_up_on_timeout_and_fail_all() {
        let handler = PendingExecutorHandler::default();
        let rx = handler.register("req-timeout".to_owned()).expect("register");
        assert_eq!(handler.pending_count(), 1);
        let err = handler
            .await_response("req-timeout", rx, Duration::from_millis(20))
            .await
            .expect_err("must time out");
        assert_eq!(err, ExecutorServerError::Timeout);
        assert_eq!(handler.pending_count(), 0);

        let rx_closed = handler.register("req-closed".to_owned()).expect("register");
        handler.fail_all();
        assert_eq!(handler.pending_count(), 0);
        let err = handler
            .await_response("req-closed", rx_closed, Duration::from_secs(1))
            .await
            .expect_err("must fail closed");
        assert_eq!(err, ExecutorServerError::Closed);
    }
}

async fn run_runtime<H, E>(
    mut inbound: tokio::sync::mpsc::UnboundedReceiver<ToRuntimeMessage>,
    outbound: UnboundedSender<ToServerMessage>,
    mut acp: AcpChannel,
    model_probes: Arc<H>,
    executor: Arc<E>,
) where
    H: ModelProbeHandler,
    E: ExecutorRequestHandler,
{
    let mut acp_open = true;
    let mut background_tasks = JoinSet::new();
    loop {
        tokio::select! {
            message = inbound.recv() => {
                let Some(message) = message else {
                    break;
                };
                match message {
                    ToRuntimeMessage::Acp(AcpMessage(raw)) => {
                        if acp_open
                            && acp.tx.unbounded_send(TransportFrame::Single(raw)).is_err()
                        {
                            acp_open = false;
                        }
                    }
                    ToRuntimeMessage::ModelProbeRequest => {
                        let model_probes = Arc::clone(&model_probes);
                        let outbound = outbound.clone();
                        background_tasks.spawn(async move {
                            let result = match model_probes.probe().await {
                                Ok(config_options) => {
                                    ModelProbeResult::Available { config_options }
                                }
                                Err(message) => ModelProbeResult::Error { message },
                            };
                            let _ = outbound.send(ToServerMessage::ModelProbeResponse { result });
                        });
                    }
                    ToRuntimeMessage::AgentsChanged => {}
                    ToRuntimeMessage::ExecutorRequest(request) => {
                        let executor = Arc::clone(&executor);
                        let outbound = outbound.clone();
                        background_tasks.spawn(async move {
                            let response =
                                executor.handle_executor(*request, outbound.clone()).await;
                            let _ = outbound
                                .send(ToServerMessage::ExecutorResponse(Box::new(response)));
                        });
                    }
                }
            }
            result = background_tasks.join_next(), if !background_tasks.is_empty() => {
                if let Some(Err(error)) = result {
                    tracing::warn!(%error, "runtime background task failed");
                }
            }
            message = acp.rx.next(), if acp_open => {
                match message {
                    Some(TransportFrame::Single(raw)) => {
                        if outbound.send(ToServerMessage::Acp(AcpMessage(raw))).is_err() {
                            break;
                        }
                    }
                    _ => acp_open = false,
                }
            }
        }
    }
}
