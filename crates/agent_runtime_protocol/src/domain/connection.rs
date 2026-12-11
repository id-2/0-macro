//! Role-oriented logical protocol connections.
//!
//! A connection hosts one ACP execution plus session-independent executor
//! traffic multiplexed over the same stream. Executor frames are dispatched to
//! an [`ExecutorRequestHandler`] on the runtime side and an
//! [`ExecutorServerHandler`] on the server side without touching the ACP
//! channel.

use std::future::Future;
use std::sync::Arc;

use agent_client_protocol::schema::v1::SessionConfigOption;
use agent_client_protocol::{Channel as AcpChannel, TransportFrame};
use futures::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;

use crate::domain::channel::Channel;
use crate::domain::schema::v0::{
    AcpMessage, ExecutorErrorCode, ExecutorEvent, ExecutorRequest, ExecutorResponse,
    ExecutorResponsePayload, ModelProbeResult, SystemEvent, ToRuntimeMessage, ToServerMessage,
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
