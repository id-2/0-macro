//! The email-code signup ceiling's counter over the shared Redis.

use chrono::{DateTime, Utc};
use rox_cache_client::RoxCache;

use crate::service::user::email_code_signup_ceiling::{NewAddressCounter, NewAddressCounts};

/// The windows the ceiling compares, in minutes, in `NewAddressCounts` order.
const WINDOWS_MINUTES: [u32; 2] = [5, 60];

impl NewAddressCounter for RoxCache {
    async fn count_new_address(&self, at: DateTime<Utc>) -> anyhow::Result<NewAddressCounts> {
        let now_unix_seconds = u64::try_from(at.timestamp())?;
        match self
            .count_email_code_signup(now_unix_seconds, &WINDOWS_MINUTES)
            .await?
            .as_slice()
        {
            &[last_five_minutes, last_hour] => Ok(NewAddressCounts {
                last_five_minutes,
                last_hour,
            }),
            counts => anyhow::bail!(
                "expected {} window counts, got {}",
                WINDOWS_MINUTES.len(),
                counts.len()
            ),
        }
    }
}
