use anyhow::Context;

use crate::RoxCache;

/// Generates the rate limit key for channel invites for a given ip
macro_rules! rox_passwordless_login_code {
    ($email:expr) => {
        format!("rtl_code:{}", $email)
    };
}

/// Generates the rate limit key for channel invites for a given ip
macro_rules! rox_passwordless_daily_login_code {
    ($email:expr) => {
        format!("rtl_code_daily:{}", $email)
    };
}

impl RoxCache {
    /// Counts one login-code attempt for an email in its minute window and
    /// returns the window's count, this attempt included.
    pub async fn count_code_attempt(
        &self,
        email: &str,
        window_seconds: i64,
    ) -> anyhow::Result<u64> {
        let normalized_email =
            email_validator::normalize_email(email).context("unable to normalize email")?;
        let key = rox_passwordless_login_code!(normalized_email);
        rox_redis::incr::incr_in_window(&self.inner, &key, window_seconds).await
    }

    /// Deletes the code rate limit for a given email
    pub async fn delete_code_rate_limit(&self, email: &str) -> anyhow::Result<()> {
        let normalized_email =
            email_validator::normalize_email(email).context("unable to normalize email")?;
        let key = rox_passwordless_login_code!(normalized_email);
        rox_redis::delete::delete(&self.inner, &key).await
    }

    /// Counts one login-code attempt for an email in its daily window and
    /// returns the window's count, this attempt included.
    pub async fn count_daily_code_attempt(
        &self,
        email: &str,
        window_seconds: i64,
    ) -> anyhow::Result<u64> {
        let normalized_email =
            email_validator::normalize_email(email).context("unable to normalize email")?;
        let key = rox_passwordless_daily_login_code!(normalized_email);
        rox_redis::incr::incr_in_window(&self.inner, &key, window_seconds).await
    }

    /// Deletes the daily code rate limit for a given email
    pub async fn delete_daily_code_rate_limit(&self, email: &str) -> anyhow::Result<()> {
        let normalized_email =
            email_validator::normalize_email(email).context("unable to normalize email")?;
        let key = rox_passwordless_daily_login_code!(normalized_email);
        rox_redis::delete::delete(&self.inner, &key).await
    }
}
