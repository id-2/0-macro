use std::time::Duration;

use futures::future::join_all;
use rox_event_broker_core::{Event, RoxEvent, RoxEventBroker};
use sqlx::{PgPool, types::Json};
use teams_core::events::{TeamMacroEvent, TeamTopicEvent};
use tokio::time::{MissedTickBehavior, interval};
use uuid::Uuid;

pub(super) async fn run(pool: PgPool, broker: impl RoxEventBroker) {
    let mut ticks = interval(Duration::from_secs(2));
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        let lease = Uuid::now_v7();
        let batch = sqlx::query_as::<_, (String, Json<Event<TeamTopicEvent>>)>(
            "WITH due AS (
                SELECT e.id FROM owner_team_event_outbox e
                WHERE e.available_at<=now()
                  AND NOT EXISTS (SELECT FROM owner_team_event_outbox earlier
                      WHERE earlier.team_id=e.team_id AND earlier.sequence<e.sequence)
                ORDER BY e.available_at,e.id LIMIT 16 FOR UPDATE SKIP LOCKED
             )
             UPDATE owner_team_event_outbox e
                SET available_at=now()+interval '2 minutes',lease_id=$1
               FROM due WHERE e.id=due.id
             RETURNING e.team_id::text,e.payload",
        )
        .bind(lease)
        .fetch_all(&pool)
        .await;
        let batch = match batch {
            Ok(batch) => batch,
            Err(error) => {
                tracing::error!(?error, "could not claim native team events");
                continue;
            }
        };
        join_all(batch.into_iter().map(|(key, Json(envelope))| {
            let pool = &pool;
            let id = envelope.event_id;
            let scheduled = broker.send_event(&TeamMacroEvent::from_event(key, envelope));
            async move {
                let sent = match scheduled {
                    Ok(task) => task.await,
                    Err(error) => {
                        tracing::error!(?error, event_id=%id, "could not schedule native team event");
                        return;
                    }
                };
                match sent {
                    Ok(Ok(())) => {
                        if let Err(error) = sqlx::query(
                            "DELETE FROM owner_team_event_outbox WHERE id=$1 AND lease_id=$2",
                        )
                        .bind(id)
                        .bind(lease)
                        .execute(pool)
                        .await
                        {
                            tracing::error!(?error, event_id=%id, "could not acknowledge native team event");
                        }
                    }
                    outcome => {
                        tracing::warn!(?outcome, event_id=%id, "native team event will be retried");
                    }
                }
            }
        }))
        .await;
    }
}
