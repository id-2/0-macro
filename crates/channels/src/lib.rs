#![deny(missing_docs)]
//! Paginated channel messages with thread previews, reactions, and attachments.

/// Domain layer: models, ports, and service.
pub mod domain;
/// Inbound layer: axum handler, AI tools, attachment adapters, and Kafka consumers.
#[cfg(any(
    feature = "inbound",
    feature = "ai_tools",
    feature = "attachment",
    feature = "kafka_consumer"
))]
pub mod inbound;
/// Outbound layer: postgres repository.
#[cfg(feature = "outbound")]
pub mod outbound;
/// Public profile allowlist projections, explicitly published channels, and subscriptions (RX-07).
pub mod public_profiles;
