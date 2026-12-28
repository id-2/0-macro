//! PostHog analytics provider.

mod person_id;
#[cfg(test)]
mod test;

use std::time::Duration;

use person_id::{hash_emails, hash_emails_in};
use serde::Serialize;

/// Longest a capture may take. Analytics run beside product requests, so a
/// slow PostHog must not hold sockets or tasks open.
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(5);

/// PostHog analytics provider for server-side event tracking.
#[derive(Clone)]
pub struct PostHogProvider {
    client: reqwest::Client,
    api_key: String,
    host: String,
}

impl PostHogProvider {
    /// Creates a new PostHog provider.
    ///
    /// - `api_key`: PostHog project API key
    /// - `host`: PostHog host
    pub fn new(api_key: String, host: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key,
            host,
        }
    }

    /// Captures an event to PostHog.
    ///
    /// - `distinct_id`: The user ID; PostHog receives its hash, never the email in it
    /// - `event_name`: Name of the event (e.g., "subscription_created")
    /// - `properties`: Additional event properties
    #[tracing::instrument(skip(self, distinct_id, properties), err)]
    pub async fn capture(
        &self,
        distinct_id: &str,
        event_name: &str,
        properties: impl Serialize,
    ) -> Result<(), reqwest::Error> {
        let url = format!("{}/i/v0/e/", self.host.trim_end_matches('/'));

        self.client
            .post(&url)
            .timeout(CAPTURE_TIMEOUT)
            .json(&capture_payload(
                &self.api_key,
                distinct_id,
                event_name,
                properties,
            ))
            .send()
            .await?
            .error_for_status()?;

        Ok(())
    }
}

/// The capture request body. Server events never carry the user's IP, so
/// GeoIP is off: otherwise PostHog would place every user at the server and
/// overwrite their person location. User ids and emails, in the distinct id
/// and in any property, leave only as hashes ([`person_id`]).
fn capture_payload(
    api_key: &str,
    distinct_id: &str,
    event_name: &str,
    properties: impl Serialize,
) -> serde_json::Value {
    let mut properties = match serde_json::to_value(properties) {
        Ok(properties @ serde_json::Value::Object(_)) => properties,
        _ => serde_json::json!({}),
    };
    hash_emails_in(&mut properties);
    properties["$geoip_disable"] = true.into();

    serde_json::json!({
        "api_key": api_key,
        "event": event_name,
        "distinct_id": hash_emails(distinct_id),
        "properties": properties,
    })
}
