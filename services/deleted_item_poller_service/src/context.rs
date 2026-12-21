use std::sync::Arc;

use {
    rox_event_broker_core::RoxEventBrokerService,
    rox_event_broker_outbound::kafka_event_publisher::KafkaEventPublisher,
    rox_event_broker_outbound::spawner::GlobalSpawner,
};

pub type PollerEventBroker = RoxEventBrokerService<KafkaEventPublisher, GlobalSpawner>;

#[derive(Clone)]
pub struct Context {
    pub db: sqlx::Pool<sqlx::Postgres>,
    pub rox_event_broker: PollerEventBroker,
    pub sqs_client: Arc<sqs_client::SQS>,
}
