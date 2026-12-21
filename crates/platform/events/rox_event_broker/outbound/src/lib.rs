#![deny(missing_docs)]
//! Part of `rox_event_broker`: the outbound adapters behind the core's ports: storage, queues and external clients.

/// Kafka adapter implementing the [`EventPublisher`](rox_event_broker_core::ports::EventPublisher) port.
pub mod kafka_event_publisher;
/// Tokio adapters implementing the [`Spawner`](rox_event_broker_core::ports::Spawner) port.
pub mod spawner;
